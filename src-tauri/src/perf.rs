//! Performance: MangoHud over games, and live figures for the Control Center.
//!
//! Games that start with a preset other than Off load MangoHud, reading a config file in
//! Console+'s runtime directory. MangoHud watches that file (inotify), so changing the preset
//! during play rewrites it and the overlay follows. Off writes `no_display`, which hides the
//! overlay while it stays loaded.
//!
//! The figures are read when asked (once a second while the Control Center shows them). The
//! NVIDIA GPU is only asked while it is already awake: querying a runtime-suspended GPU would
//! wake it, which on a hybrid laptop costs battery.

use crate::{
    model::{DeckError, Result},
    AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::State;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OverlayPreset {
    #[default]
    Off,
    Fps,
    Compact,
    Full,
}

/// The MangoHud options for a preset.
fn mangohud_options(preset: OverlayPreset) -> &'static str {
    match preset {
        OverlayPreset::Off => "no_display\n",
        OverlayPreset::Fps => "fps_only\nposition=top-left\nbackground_alpha=0.35\nfont_size=22\n",
        OverlayPreset::Compact => {
            "horizontal\nhud_compact\nfps\nframetime=0\ncpu_stats\ngpu_stats\nram\nvram\n\
             position=top-left\nbackground_alpha=0.35\nfont_size=20\n"
        }
        OverlayPreset::Full => {
            "fps\nframetime\nframe_timing\ncpu_stats\ncpu_temp\ncpu_mhz\ngpu_stats\ngpu_temp\n\
             gpu_core_clock\nram\nvram\nwine\nengine_version\nresolution\n\
             position=top-left\nbackground_alpha=0.45\nfont_size=20\n"
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    runtime
        .is_absolute()
        .then(|| runtime.join("consoleplus/mangohud.conf"))
}

/// MangoHud's preload library, as the `mangohud` script names it: the dynamic linker
/// expands `$LIB` to the 32- or 64-bit library directory.
const MANGOHUD_PRELOAD: &str = "/usr/$LIB/mangohud/libMangoHud_shim.so";

fn installed() -> bool {
    Path::new("/usr/lib/mangohud/libMangoHud_shim.so").exists()
        || Path::new("/usr/lib64/mangohud/libMangoHud_shim.so").exists()
}

async fn write_config(preset: OverlayPreset) -> Result<()> {
    let Some(path) = config_path() else {
        return Err(DeckError::new(
            "performance",
            "No runtime directory for the overlay.",
        ));
    };
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    // Written in place rather than renamed over: MangoHud watches the file itself.
    tokio::fs::write(&path, mangohud_options(preset)).await?;
    Ok(())
}

/// Prepares a game launch: with a preset, loads MangoHud through the environment (or
/// gamescope's own mangoapp) reading Console+'s config. Returns whether it is loaded, and the
/// gamescope flag to add.
pub async fn prepare_launch(
    preset: OverlayPreset,
    environment: &mut BTreeMap<String, String>,
    gamescope: bool,
) -> (bool, Option<&'static str>) {
    if preset == OverlayPreset::Off || !installed() {
        return (false, None);
    }
    let Some(path) = config_path() else {
        return (false, None);
    };
    if write_config(preset).await.is_err() {
        return (false, None);
    }
    (true, mangohud_environment(&path, environment, gamescope))
}

fn mangohud_environment(
    config: &Path,
    environment: &mut BTreeMap<String, String>,
    gamescope: bool,
) -> Option<&'static str> {
    environment.insert(
        "MANGOHUD_CONFIGFILE".into(),
        config.to_string_lossy().into_owned(),
    );
    if gamescope {
        return Some("--mangoapp");
    }
    environment.insert("MANGOHUD".into(), "1".into());
    let preload = environment.remove("LD_PRELOAD").unwrap_or_default();
    let preload = if preload.split(':').any(|lib| lib == MANGOHUD_PRELOAD) {
        preload
    } else if preload.is_empty() {
        MANGOHUD_PRELOAD.to_owned()
    } else {
        format!("{preload}:{MANGOHUD_PRELOAD}")
    };
    environment.insert("LD_PRELOAD".into(), preload);
    None
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayState {
    installed: bool,
    /// The running game loaded MangoHud, so presets change during play.
    live: bool,
}

#[tauri::command]
pub async fn perf_overlay_state(state: State<'_, AppState>) -> Result<OverlayState> {
    let live = state
        .running
        .lock()
        .await
        .as_ref()
        .is_some_and(|session| session.mangohud);
    Ok(OverlayState {
        installed: installed(),
        live,
    })
}

/// Changes the overlay over the running game, when it loaded MangoHud.
#[tauri::command]
pub async fn set_perf_overlay_live(
    state: State<'_, AppState>,
    preset: OverlayPreset,
) -> Result<bool> {
    crate::ensure_unlocked(&state)?;
    let live = state
        .running
        .lock()
        .await
        .as_ref()
        .is_some_and(|session| session.mangohud);
    if live {
        write_config(preset).await?;
    }
    Ok(live)
}

// ---------------------------------------------------------------------------
// Live figures
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Percent of all cores; absent on the first reading.
    cpu_percent: Option<f32>,
    cpu_temp: Option<f32>,
    memory_used: u64,
    memory_total: u64,
    gpus: Vec<GpuFigures>,
    game: Option<GameFigures>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuFigures {
    /// intel, nvidia, amd or other.
    kind: &'static str,
    name: String,
    /// Runtime-suspended: not asked, to keep it asleep.
    asleep: bool,
    busy_percent: Option<f32>,
    temp: Option<f32>,
    clock_mhz: Option<u32>,
    memory_used: Option<u64>,
    memory_total: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameFigures {
    cpu_percent: Option<f32>,
    memory_bytes: Option<u64>,
}

/// Busy and total jiffies from /proc/stat's first line.
fn cpu_times(stat: &str) -> Option<(u64, u64)> {
    let fields = stat
        .lines()
        .next()?
        .strip_prefix("cpu ")?
        .split_whitespace()
        .map(|field| field.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if fields.len() < 4 {
        return None;
    }
    // user nice system idle iowait irq softirq steal (guest time is already in user).
    let idle = fields[3] + fields.get(4).copied().unwrap_or(0);
    let total = fields.iter().take(8).sum::<u64>();
    Some((total - idle, total))
}

fn meminfo_kib(meminfo: &str, key: &str) -> Option<u64> {
    meminfo
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

static CPU: Mutex<Option<(u64, u64)>> = Mutex::new(None);
static GAME: Mutex<Option<(String, u64, Instant)>> = Mutex::new(None);

fn percent(busy: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (busy as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
    }
}

async fn cpu_percent() -> Option<f32> {
    let (busy, total) = cpu_times(&tokio::fs::read_to_string("/proc/stat").await.ok()?)?;
    let mut previous = CPU.lock().unwrap_or_else(|e| e.into_inner());
    let result = previous.map(|(last_busy, last_total)| {
        percent(
            busy.saturating_sub(last_busy),
            total.saturating_sub(last_total),
        )
    });
    *previous = Some((busy, total));
    result
}

async fn read_number(path: impl AsRef<Path>) -> Option<u64> {
    tokio::fs::read_to_string(path)
        .await
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The CPU package temperature from the first CPU sensor driver found.
async fn cpu_temp() -> Option<f32> {
    let mut entries = tokio::fs::read_dir("/sys/class/hwmon").await.ok()?;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = tokio::fs::read_to_string(entry.path().join("name"))
            .await
            .unwrap_or_default();
        if matches!(
            name.trim(),
            "coretemp" | "k10temp" | "zenpower" | "cpu_thermal"
        ) {
            if let Some(milli) = read_number(entry.path().join("temp1_input")).await {
                return Some(milli as f32 / 1000.0);
            }
        }
    }
    None
}

async fn nvidia_figures(gpu: &mut GpuFigures) {
    let Ok(Ok(out)) = tokio::time::timeout(
        Duration::from_secs(2),
        tokio::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,utilization.gpu,temperature.gpu,clocks.gr,memory.used,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .kill_on_drop(true)
            .output(),
    )
    .await
    else {
        return;
    };
    if let Some(figures) = parse_nvidia_smi(&String::from_utf8_lossy(&out.stdout)) {
        gpu.name = figures.0;
        gpu.busy_percent = figures.1;
        gpu.temp = figures.2;
        gpu.clock_mhz = figures.3;
        gpu.memory_used = figures.4;
        gpu.memory_total = figures.5;
    }
}

type NvidiaFigures = (
    String,
    Option<f32>,
    Option<f32>,
    Option<u32>,
    Option<u64>,
    Option<u64>,
);

fn parse_nvidia_smi(output: &str) -> Option<NvidiaFigures> {
    let fields = output
        .lines()
        .next()?
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    if fields.len() < 6 {
        return None;
    }
    let mib = |value: &str| value.parse::<u64>().ok().map(|mib| mib * 1024 * 1024);
    Some((
        fields[0].to_owned(),
        fields[1].parse().ok(),
        fields[2].parse().ok(),
        fields[3].parse().ok(),
        mib(fields[4]),
        mib(fields[5]),
    ))
}

async fn gpus() -> Vec<GpuFigures> {
    let mut list = Vec::new();
    let Ok(mut devices) = tokio::fs::read_dir("/sys/bus/pci/devices").await else {
        return list;
    };
    while let Ok(Some(device)) = devices.next_entry().await {
        let path = device.path();
        let class = tokio::fs::read_to_string(path.join("class"))
            .await
            .unwrap_or_default();
        if !class.trim().starts_with("0x03") {
            continue;
        }
        let vendor = tokio::fs::read_to_string(path.join("vendor"))
            .await
            .unwrap_or_default();
        let (kind, name) = match vendor.trim() {
            "0x8086" => ("intel", "Intel graphics"),
            "0x10de" => ("nvidia", "NVIDIA graphics"),
            "0x1002" => ("amd", "AMD graphics"),
            _ => ("other", "Graphics"),
        };
        let asleep = tokio::fs::read_to_string(path.join("power/runtime_status"))
            .await
            .is_ok_and(|status| status.trim() == "suspended");
        let mut gpu = GpuFigures {
            kind,
            name: name.into(),
            asleep,
            busy_percent: None,
            temp: None,
            clock_mhz: None,
            memory_used: None,
            memory_total: None,
        };
        if !asleep {
            match kind {
                "nvidia" => nvidia_figures(&mut gpu).await,
                "intel" => gpu.clock_mhz = intel_clock(&path).await,
                "amd" => {
                    gpu.busy_percent = read_number(path.join("gpu_busy_percent"))
                        .await
                        .map(|value| value as f32);
                    gpu.memory_used = read_number(path.join("mem_info_vram_used")).await;
                    gpu.memory_total = read_number(path.join("mem_info_vram_total")).await;
                    gpu.temp = device_temp(&path).await;
                }
                _ => (),
            }
        }
        list.push(gpu);
    }
    list.sort_by_key(|gpu| gpu.kind != "nvidia" && gpu.kind != "amd");
    list
}

/// i915 reports gt_cur_freq_mhz on its DRM card; xe reports per tile and GT.
async fn intel_clock(device: &Path) -> Option<u32> {
    let mut cards = tokio::fs::read_dir(device.join("drm")).await.ok()?;
    while let Ok(Some(card)) = cards.next_entry().await {
        let name = card.file_name();
        if !name.to_string_lossy().starts_with("card") {
            continue;
        }
        let drm = Path::new("/sys/class/drm").join(&name);
        for file in [
            drm.join("gt_cur_freq_mhz"),
            drm.join("device/tile0/gt0/freq0/cur_freq"),
        ] {
            if let Some(mhz) = read_number(&file).await {
                return u32::try_from(mhz).ok();
            }
        }
    }
    None
}

async fn device_temp(device: &Path) -> Option<f32> {
    let mut sensors = tokio::fs::read_dir(device.join("hwmon")).await.ok()?;
    let sensor = sensors.next_entry().await.ok()??;
    read_number(sensor.path().join("temp1_input"))
        .await
        .map(|milli| milli as f32 / 1000.0)
}

/// The running game's share of the machine, from its unit's cgroup.
async fn game_figures(state: &AppState) -> Option<GameFigures> {
    let unit = state.running.lock().await.as_ref()?.unit.clone();
    let group = crate::system::output(
        "systemctl",
        &[
            "--user",
            "show",
            "--property=ControlGroup",
            "--value",
            &unit,
        ],
    )
    .await
    .ok()?;
    let group = String::from_utf8_lossy(&group.stdout);
    let group = group.trim();
    if group.is_empty() || group.contains("..") {
        return None;
    }
    let base = Path::new("/sys/fs/cgroup").join(group.trim_start_matches('/'));
    let usage = tokio::fs::read_to_string(base.join("cpu.stat"))
        .await
        .ok()
        .and_then(|stat| {
            stat.lines()
                .find_map(|line| line.strip_prefix("usage_usec "))
                .and_then(|value| value.trim().parse::<u64>().ok())
        });
    let now = Instant::now();
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    let cpu_percent = usage.and_then(|usage| {
        let mut previous = GAME.lock().unwrap_or_else(|e| e.into_inner());
        let result = previous
            .as_ref()
            .filter(|(last_unit, _, _)| *last_unit == unit)
            .map(|(_, last, at)| {
                let elapsed = now.duration_since(*at).as_micros().max(1) as f32;
                (usage.saturating_sub(*last) as f32 / elapsed / cores * 100.0).clamp(0.0, 100.0)
            });
        *previous = Some((unit.clone(), usage, now));
        result
    });
    Some(GameFigures {
        cpu_percent,
        memory_bytes: read_number(base.join("memory.current")).await,
    })
}

#[tauri::command]
pub async fn perf_snapshot(state: State<'_, AppState>) -> Result<Snapshot> {
    let meminfo = tokio::fs::read_to_string("/proc/meminfo")
        .await
        .unwrap_or_default();
    let total = meminfo_kib(&meminfo, "MemTotal").unwrap_or(0) * 1024;
    let available = meminfo_kib(&meminfo, "MemAvailable").unwrap_or(0) * 1024;
    let (cpu_percent, cpu_temp, gpus, game) =
        tokio::join!(cpu_percent(), cpu_temp(), gpus(), game_figures(&state));
    Ok(Snapshot {
        cpu_percent,
        cpu_temp,
        memory_used: total.saturating_sub(available),
        memory_total: total,
        gpus,
        game,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cpu_times_and_memory() {
        let stat = "cpu  100 5 50 800 20 3 2 0 0 0\ncpu0 1 2 3 4\n";
        // Busy: user+nice+system+irq+softirq+steal; idle: idle+iowait.
        assert_eq!(cpu_times(stat), Some((160, 980)));
        assert_eq!(cpu_times("intr 1 2 3"), None);
        let meminfo = "MemTotal:       16000000 kB\nMemFree: 1 kB\nMemAvailable:    6000000 kB\n";
        assert_eq!(meminfo_kib(meminfo, "MemTotal"), Some(16_000_000));
        assert_eq!(meminfo_kib(meminfo, "MemAvailable"), Some(6_000_000));
        assert_eq!(percent(50, 200), 25.0);
        assert_eq!(percent(1, 0), 0.0);
    }

    #[test]
    fn parses_nvidia_smi() {
        let (name, busy, temp, clock, used, total) =
            parse_nvidia_smi("NVIDIA GeForce RTX 4050 Laptop GPU, 37, 52, 1605, 812, 6141\n")
                .unwrap();
        assert_eq!(name, "NVIDIA GeForce RTX 4050 Laptop GPU");
        assert_eq!((busy, temp, clock), (Some(37.0), Some(52.0), Some(1605)));
        assert_eq!(used, Some(812 * 1024 * 1024));
        assert_eq!(total, Some(6141 * 1024 * 1024));
        // A field the driver can't report reads "[N/A]".
        let (_, busy, ..) = parse_nvidia_smi("GPU, [N/A], 40, 300, 1, 2").unwrap();
        assert_eq!(busy, None);
        assert!(parse_nvidia_smi("").is_none());
    }

    #[test]
    fn launch_environment_loads_mangohud_once() {
        // Off never touches the environment (and needs no MangoHud to decide that).
        let mut env = BTreeMap::new();
        assert_eq!(
            tauri::async_runtime::block_on(prepare_launch(OverlayPreset::Off, &mut env, false)),
            (false, None)
        );
        assert!(env.is_empty());
        let config = Path::new("/run/user/1000/consoleplus/mangohud.conf");
        let mut env = BTreeMap::from([("LD_PRELOAD".to_owned(), "/x.so".to_owned())]);
        assert_eq!(mangohud_environment(config, &mut env, false), None);
        assert_eq!(env["MANGOHUD"], "1");
        assert_eq!(env["LD_PRELOAD"], format!("/x.so:{MANGOHUD_PRELOAD}"));
        // Already preloaded: not added twice.
        assert_eq!(mangohud_environment(config, &mut env, false), None);
        assert_eq!(env["LD_PRELOAD"], format!("/x.so:{MANGOHUD_PRELOAD}"));
        // Under gamescope, its mangoapp draws the overlay instead of a preload.
        let mut env = BTreeMap::new();
        assert_eq!(
            mangohud_environment(config, &mut env, true),
            Some("--mangoapp")
        );
        assert!(
            !env.contains_key("LD_PRELOAD")
                && env["MANGOHUD_CONFIGFILE"].ends_with("mangohud.conf")
        );
    }
}

#[cfg(test)]
mod machine {
    use super::*;

    /// Reads this machine's figures: `cargo test -- --ignored reads_this_machine --nocapture`.
    #[test]
    #[ignore]
    fn reads_this_machine() {
        tauri::async_runtime::block_on(async {
            cpu_percent().await;
            tokio::time::sleep(Duration::from_millis(500)).await;
            println!("cpu {:?}% temp {:?}", cpu_percent().await, cpu_temp().await);
            for gpu in gpus().await {
                println!(
                    "{} {} asleep={} busy={:?} temp={:?} clock={:?} mem={:?}/{:?}",
                    gpu.kind,
                    gpu.name,
                    gpu.asleep,
                    gpu.busy_percent,
                    gpu.temp,
                    gpu.clock_mhz,
                    gpu.memory_used,
                    gpu.memory_total
                );
            }
        });
    }
}
