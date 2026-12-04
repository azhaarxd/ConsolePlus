//! A system-wide equaliser. Console+ runs PipeWire's filter-chain (ten biquad bands) as its own
//! user unit: a virtual sink that becomes the default output and plays into the chosen
//! device. Nothing is written to PipeWire's or WirePlumber's own configuration; the graph lives
//! in Console+'s runtime directory and the settings in ~/.config/consoleplus/equalizer.json.
//!
//! Each output device keeps its own preset and gains. Gains change live through the filter's
//! Props; choosing another output restarts the filter towards it with that device's profile.

use crate::{
    model::{DeckError, Result},
    AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::State;
use tokio::sync::Mutex;

const UNIT: &str = "consoleplus-equalizer.service";
/// The filter's sink, the one apps play into.
pub const SINK: &str = "consoleplus_eq";
const DESCRIPTION: &str = "Console+ Equalizer";
pub const BANDS: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
const MAX_GAIN: f32 = 12.0;

/// One change at a time: start, stop and retarget each take a few steps.
static BUSY: Mutex<()> = Mutex::const_new(());

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Flat,
    Bass,
    Vocal,
    Treble,
    Custom,
}

impl Preset {
    fn gains(self) -> Option<[f32; 10]> {
        Some(match self {
            Preset::Flat => [0.0; 10],
            Preset::Bass => [6.0, 5.0, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
            Preset::Vocal => [-2.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, 0.0, -1.0],
            Preset::Treble => [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 4.0, 5.0, 6.0],
            Preset::Custom => return None,
        })
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    preset: Preset,
    gains: [f32; 10],
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    enabled: bool,
    /// The output the filter plays into (a PipeWire node name).
    target: Option<String>,
    #[serde(default)]
    profiles: BTreeMap<String, Profile>,
}

fn saved_path(config_home: &Path) -> PathBuf {
    config_home.join("consoleplus/equalizer.json")
}

async fn load(config_home: &Path) -> Saved {
    tokio::fs::read(saved_path(config_home))
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

async fn save(config_home: &Path, saved: &Saved) -> Result<()> {
    let path = saved_path(config_home);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let temporary = path.with_extension("json.tmp");
    tokio::fs::write(&temporary, serde_json::to_vec_pretty(saved)?).await?;
    tokio::fs::rename(temporary, path).await?;
    Ok(())
}

fn graph_path() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    runtime
        .is_absolute()
        .then(|| runtime.join("consoleplus/equalizer.conf"))
}

/// PipeWire node names are plain identifiers; anything else is refused rather than quoted.
fn valid_node_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'@'))
}

fn clamp_gains(gains: &[f32]) -> Option<[f32; 10]> {
    let gains: [f32; 10] = gains.try_into().ok()?;
    gains
        .iter()
        .all(|gain| gain.is_finite())
        .then(|| gains.map(|gain| gain.clamp(-MAX_GAIN, MAX_GAIN)))
}

/// A filter-chain process configuration, after PipeWire's own filter-chain.conf.
fn graph(target: &str, gains: &[f32; 10]) -> String {
    let mut nodes = String::new();
    let mut links = String::new();
    for (index, (freq, gain)) in BANDS.iter().zip(gains).enumerate() {
        let label = match index {
            0 => "bq_lowshelf",
            9 => "bq_highshelf",
            _ => "bq_peaking",
        };
        let q = if label == "bq_peaking" { 1.41 } else { 0.71 };
        nodes.push_str(&format!(
            "          {{ type = builtin name = eq_band_{n} label = {label} control = {{ \"Freq\" = {freq:.1} \"Q\" = {q:.2} \"Gain\" = {gain:.1} }} }}\n",
            n = index + 1
        ));
        if index > 0 {
            links.push_str(&format!(
                "          {{ output = \"eq_band_{index}:Out\" input = \"eq_band_{n}:In\" }}\n",
                n = index + 1
            ));
        }
    }
    format!(
        r#"# Written by Console+ for its equaliser. Changes here are replaced.
context.properties = {{
    log.level = 0
}}
context.spa-libs = {{
    audio.convert.* = audioconvert/libspa-audioconvert
    support.*       = support/libspa-support
}}
context.modules = [
    {{ name = libpipewire-module-rt args = {{ }} flags = [ ifexists nofail ] }}
    {{ name = libpipewire-module-protocol-native }}
    {{ name = libpipewire-module-client-node }}
    {{ name = libpipewire-module-adapter }}
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "{DESCRIPTION}"
        media.name = "{DESCRIPTION}"
        filter.graph = {{
          nodes = [
{nodes}          ]
          links = [
{links}          ]
        }}
        audio.channels = 2
        audio.position = [ FL FR ]
        capture.props = {{
          node.name = "{SINK}"
          media.class = Audio/Sink
          priority.session = 0
          priority.driver = 0
        }}
        playback.props = {{
          node.name = "{SINK}.output"
          node.passive = true
          target.object = "{target}"
          stream.dont-remix = true
        }}
      }}
    }}
]
"#
    )
}

async fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = tokio::time::timeout(
        Duration::from_secs(4),
        tokio::process::Command::new(program)
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

async fn default_sink() -> Option<String> {
    run("pactl", &["get-default-sink"])
        .await
        .map(|name| name.trim().to_owned())
        .filter(|name| valid_node_name(name))
}

async fn sink_present() -> bool {
    run("pactl", &["list", "short", "sinks"])
        .await
        .is_some_and(|list| {
            list.lines()
                .any(|line| line.split('\t').nth(1) == Some(SINK))
        })
}

pub async fn running() -> bool {
    run("systemctl", &["--user", "is-active", "--quiet", UNIT])
        .await
        .is_some()
}

pub fn easy_effects_running() -> bool {
    std::fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            std::fs::read_to_string(entry.path().join("comm"))
                .is_ok_and(|comm| comm.trim() == "easyeffects")
        })
    })
}

/// The PipeWire id of the filter's sink, for setting its controls.
async fn node_id() -> Option<u64> {
    let dump = run("pw-dump", &[]).await?;
    let objects: Vec<serde_json::Value> = serde_json::from_str(&dump).ok()?;
    objects.iter().find_map(|object| {
        let props = object.get("info")?.get("props")?;
        (object.get("type")?.as_str()? == "PipeWire:Interface:Node"
            && props.get("node.name")?.as_str()? == SINK)
            .then(|| object.get("id")?.as_u64())
            .flatten()
    })
}

fn props_param(gains: &[f32; 10]) -> String {
    let params = gains
        .iter()
        .enumerate()
        .map(|(index, gain)| format!("\"eq_band_{}:Gain\" {gain:.1}", index + 1))
        .collect::<Vec<_>>()
        .join(" ");
    format!("{{ params = [ {params} ] }}")
}

async fn set_live(gains: &[f32; 10]) -> Result<()> {
    let id = node_id()
        .await
        .ok_or_else(|| DeckError::new("equalizer", "The equalizer isn't running."))?;
    run(
        "pw-cli",
        &["set-param", &id.to_string(), "Props", &props_param(gains)],
    )
    .await
    .map(|_| ())
    .ok_or_else(|| DeckError::new("equalizer", "PipeWire didn't take the new levels."))
}

/// Starts (or restarts) the filter towards `target`. With `make_default`, apps then play
/// through it.
async fn start(target: &str, gains: &[f32; 10], make_default: bool) -> Result<()> {
    if !valid_node_name(target) || target == SINK {
        return Err(DeckError::new("equalizer", "Choose a sound output first."));
    }
    let path = graph_path()
        .ok_or_else(|| DeckError::new("equalizer", "No runtime directory for the equalizer."))?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, graph(target, gains)).await?;
    let _ = run("systemctl", &["--user", "stop", UNIT]).await;
    let path = path.to_string_lossy().into_owned();
    run(
        "systemd-run",
        &[
            "--user",
            "--quiet",
            "--collect",
            "--unit",
            UNIT,
            "--property=Description=Console+ equalizer",
            "--",
            "/usr/bin/pipewire",
            "-c",
            &path,
        ],
    )
    .await
    .ok_or_else(|| DeckError::new("equalizer", "PipeWire couldn't start the equalizer."))?;
    for _ in 0..30 {
        if sink_present().await {
            if make_default {
                run("pactl", &["set-default-sink", SINK])
                    .await
                    .ok_or_else(|| {
                        DeckError::new("equalizer", "Couldn't send sound through the equalizer.")
                    })?;
            }
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = run("systemctl", &["--user", "stop", UNIT]).await;
    Err(DeckError::new(
        "equalizer",
        "The equalizer didn't appear in PipeWire.",
    ))
}

/// Stops the filter, first handing the default output back to its target.
async fn stop(target: Option<&str>) {
    if default_sink().await.as_deref() == Some(SINK) {
        if let Some(target) = target.filter(|name| valid_node_name(name)) {
            let _ = run("pactl", &["set-default-sink", target]).await;
        }
    }
    let _ = run("systemctl", &["--user", "stop", UNIT]).await;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EqState {
    available: bool,
    enabled: bool,
    running: bool,
    /// The output it plays into.
    target: Option<String>,
    preset: Preset,
    gains: [f32; 10],
    bands: [f32; 10],
    easy_effects: bool,
}

async fn current_state(config_home: &Path) -> EqState {
    let saved = load(config_home).await;
    let profile = saved
        .target
        .as_ref()
        .and_then(|target| saved.profiles.get(target))
        .copied()
        .unwrap_or_default();
    EqState {
        available: Path::new("/usr/bin/pipewire").exists(),
        enabled: saved.enabled,
        running: running().await,
        target: saved.target,
        preset: profile.preset,
        gains: profile.gains,
        bands: BANDS,
        easy_effects: easy_effects_running(),
    }
}

#[tauri::command]
pub async fn equalizer_state(state: State<'_, AppState>) -> Result<EqState> {
    Ok(current_state(&state.config_home).await)
}

#[tauri::command]
pub async fn set_equalizer(state: State<'_, AppState>, enabled: bool) -> Result<EqState> {
    crate::ensure_unlocked(&state)?;
    let _busy = BUSY.lock().await;
    let mut saved = load(&state.config_home).await;
    if enabled {
        let target = match default_sink().await {
            Some(sink) if sink != SINK => sink,
            _ => saved
                .target
                .clone()
                .ok_or_else(|| DeckError::new("equalizer", "Choose a sound output first."))?,
        };
        let profile = saved.profiles.get(&target).copied().unwrap_or_default();
        start(&target, &profile.gains, true).await?;
        saved.target = Some(target);
    } else {
        stop(saved.target.as_deref()).await;
    }
    saved.enabled = enabled;
    save(&state.config_home, &saved).await?;
    Ok(current_state(&state.config_home).await)
}

async fn update_profile(state: &AppState, change: impl FnOnce(&mut Profile)) -> Result<EqState> {
    let _busy = BUSY.lock().await;
    let mut saved = load(&state.config_home).await;
    let target = match saved.target.clone() {
        Some(target) => target,
        None => default_sink()
            .await
            .filter(|sink| sink != SINK)
            .ok_or_else(|| DeckError::new("equalizer", "Choose a sound output first."))?,
    };
    let profile = saved.profiles.entry(target.clone()).or_default();
    change(profile);
    let gains = profile.gains;
    saved.target = Some(target);
    save(&state.config_home, &saved).await?;
    if running().await {
        set_live(&gains).await?;
    }
    Ok(current_state(&state.config_home).await)
}

#[tauri::command]
pub async fn set_equalizer_preset(state: State<'_, AppState>, preset: Preset) -> Result<EqState> {
    crate::ensure_unlocked(&state)?;
    update_profile(&state, |profile| {
        profile.preset = preset;
        if let Some(gains) = preset.gains() {
            profile.gains = gains;
        }
    })
    .await
}

#[tauri::command]
pub async fn set_equalizer_gains(state: State<'_, AppState>, gains: Vec<f32>) -> Result<EqState> {
    crate::ensure_unlocked(&state)?;
    let gains = clamp_gains(&gains)
        .ok_or_else(|| DeckError::new("equalizer", "The equalizer has ten bands."))?;
    update_profile(&state, |profile| {
        profile.preset = Preset::Custom;
        profile.gains = gains;
    })
    .await
}

/// After a restart or reboot: an equaliser left on comes back.
pub async fn restore(config_home: PathBuf) {
    let _busy = BUSY.lock().await;
    let saved = load(&config_home).await;
    if !saved.enabled || running().await {
        return;
    }
    if let Some(target) = &saved.target {
        let gains = saved
            .profiles
            .get(target)
            .copied()
            .unwrap_or_default()
            .gains;
        if let Err(error) = start(target, &gains, true).await {
            eprintln!("Console+: equalizer: {}", error.message);
        }
    }
}

/// Choosing another output while the equaliser runs sends the equaliser there instead of
/// bypassing it. Returns false when the equaliser isn't running.
pub async fn retarget(config_home: &Path, target: &str) -> Result<bool> {
    let _busy = BUSY.lock().await;
    if !running().await {
        return Ok(false);
    }
    let mut saved = load(config_home).await;
    let gains = saved
        .profiles
        .get(target)
        .copied()
        .unwrap_or_default()
        .gains;
    start(target, &gains, true).await?;
    saved.target = Some(target.to_owned());
    save(config_home, &saved).await?;
    Ok(true)
}

/// The output the equaliser plays into, while it runs.
pub async fn active_target(config_home: &Path) -> Option<String> {
    if !running().await {
        return None;
    }
    load(config_home).await.target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_chains_ten_bands_into_the_target() {
        let text = graph(
            "alsa_output.pci-0000_00_1f.3.HiFi__Speaker__sink",
            &Preset::Bass.gains().unwrap(),
        );
        assert_eq!(text.matches("type = builtin").count(), 10);
        assert_eq!(text.matches("output = \"eq_band_").count(), 9);
        assert!(text.contains(
            "label = bq_lowshelf control = { \"Freq\" = 32.0 \"Q\" = 0.71 \"Gain\" = 6.0 }"
        ));
        assert!(text.contains("name = eq_band_10 label = bq_highshelf"));
        assert!(text.contains("{ output = \"eq_band_9:Out\" input = \"eq_band_10:In\" }"));
        assert!(
            text.contains("target.object = \"alsa_output.pci-0000_00_1f.3.HiFi__Speaker__sink\"")
        );
        assert!(text.contains("node.name = \"consoleplus_eq\""));
    }

    #[test]
    fn checks_names_and_gains() {
        assert!(valid_node_name("bluez_output.AA_BB_CC_DD_EE_FF.1"));
        assert!(!valid_node_name("x\" } ] evil = {"));
        assert!(!valid_node_name(""));
        assert_eq!(
            clamp_gains(&[20.0, -30.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5]).unwrap()[..2],
            [12.0, -12.0]
        );
        assert!(clamp_gains(&[0.0; 9]).is_none());
        assert!(clamp_gains(&[f32::NAN; 10]).is_none());
        assert!(
            props_param(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -2.5])
                .starts_with("{ params = [ \"eq_band_1:Gain\" 1.0 \"eq_band_2:Gain\" 0.0 ")
        );
        assert!(props_param(&[0.0; 10]).ends_with("\"eq_band_10:Gain\" 0.0 ] }"));
        assert!(Preset::Custom.gains().is_none());
    }

    /// Starts the filter towards the current default output without making it the default,
    /// changes one band, and stops it: `cargo test -- --ignored runs_in_pipewire --nocapture`.
    #[test]
    #[ignore]
    fn runs_in_pipewire() {
        tauri::async_runtime::block_on(async {
            let target = default_sink().await.expect("a default output");
            assert_ne!(target, SINK);
            start(&target, &[0.0; 10], false).await.expect("started");
            assert!(running().await && sink_present().await);
            assert_eq!(default_sink().await.as_deref(), Some(target.as_str()));
            let id = node_id().await.expect("node id");
            let mut gains = [0.0; 10];
            gains[0] = 4.5;
            set_live(&gains).await.expect("set");
            // pw-dump lists Props params as name, value pairs.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let dump = run("pw-dump", &[&id.to_string()]).await.unwrap_or_default();
            let compact: String = dump.split_whitespace().collect();
            let reported = compact.contains("\"eq_band_1:Gain\",4.5");
            stop(Some(&target)).await;
            println!("filter node {id}; band 1 gain now 4.5: {reported}");
            assert!(reported);
            assert!(!running().await && !sink_present().await);
            assert_eq!(default_sink().await.as_deref(), Some(target.as_str()));
        });
    }
}
