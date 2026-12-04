//! What Settings → About and Storage show: the system's identity, hardware and disk use.

use crate::system;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    pub os: String,
    pub kernel: String,
    pub hostname: String,
    pub cpu: String,
    pub cores: usize,
    pub memory_bytes: u64,
    pub gpus: Vec<String>,
    pub compositor: Option<String>,
    pub version: &'static str,
    pub uptime_seconds: u64,
}

async fn read(path: impl AsRef<Path>) -> String {
    tokio::fs::read_to_string(path).await.unwrap_or_default()
}

fn os_release_name(text: &str) -> Option<String> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(|value| value.trim().trim_matches('"').to_string())
    };
    value("PRETTY_NAME").or_else(|| value("NAME"))
}

fn cpu_model(cpuinfo: &str) -> (String, usize) {
    let model = cpuinfo
        .lines()
        .find_map(|line| {
            line.strip_prefix("model name")?
                .split_once(':')
                .map(|(_, v)| v.trim().to_string())
        })
        .unwrap_or_else(|| "Unknown processor".into());
    let cores = cpuinfo
        .lines()
        .filter(|line| line.starts_with("processor"))
        .count();
    (model, cores)
}

fn mem_total(meminfo: &str) -> u64 {
    meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))
        .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
        .map_or(0, |kib| kib * 1024)
}

/// Graphics adapters from `lspci -mm`: the marketing name in brackets when there is one.
fn gpus(lspci: &str) -> Vec<String> {
    lspci
        .lines()
        .filter_map(|line| {
            let fields = shlex::split(line)?;
            let class = fields.get(1)?;
            if ![
                "VGA compatible controller",
                "3D controller",
                "Display controller",
            ]
            .contains(&class.as_str())
            {
                return None;
            }
            let vendor = fields.get(2)?;
            let vendor = if vendor.contains("AMD") || vendor.contains("ATI") {
                "AMD"
            } else {
                vendor.split_whitespace().next().unwrap_or(vendor)
            };
            let device = fields.get(3)?;
            let name = match (device.find('['), device.rfind(']')) {
                (Some(start), Some(end)) if end > start => &device[start + 1..end],
                _ => device.as_str(),
            };
            Some(format!("{vendor} {name}"))
        })
        .collect()
}

pub async fn about() -> About {
    let (cpu, cores) = cpu_model(&read("/proc/cpuinfo").await);
    let lspci = system::output("lspci", &["-mm"])
        .await
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
    let compositor = system::output("hyprctl", &["version", "-j"])
        .await
        .ok()
        .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).ok())
        .and_then(|version| {
            version["tag"]
                .as_str()
                .map(|tag| format!("Hyprland {}", tag.trim_start_matches('v')))
        });
    About {
        os: os_release_name(&read("/etc/os-release").await).unwrap_or_else(|| "Linux".into()),
        kernel: read("/proc/sys/kernel/osrelease").await.trim().to_string(),
        hostname: read("/proc/sys/kernel/hostname").await.trim().to_string(),
        cpu,
        cores,
        memory_bytes: mem_total(&read("/proc/meminfo").await),
        gpus: gpus(&lspci),
        compositor,
        version: env!("CARGO_PKG_VERSION"),
        uptime_seconds: read("/proc/uptime")
            .await
            .split_whitespace()
            .next()
            .and_then(|seconds| seconds.parse::<f64>().ok())
            .map_or(0, |seconds| seconds as u64),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub mount: String,
    pub size: u64,
    pub used: u64,
    pub available: u64,
}

fn parse_df(text: &str) -> Vec<Volume> {
    let mut seen = Vec::new();
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let source = fields.next()?.to_string();
            let mount = fields.next()?.to_string();
            let size = fields.next()?.parse().ok()?;
            let used = fields.next()?.parse().ok()?;
            let available = fields.next()?.parse().ok()?;
            // /home on the same filesystem as / is the same space.
            if seen.contains(&source) {
                return None;
            }
            seen.push(source);
            Some(Volume {
                mount,
                size,
                used,
                available,
            })
        })
        .collect()
}

/// The system disk, and /home when it's separate.
pub async fn volumes(home: &Path) -> Vec<Volume> {
    let home = home.to_string_lossy();
    system::output(
        "df",
        &["-B1", "--output=source,target,size,used,avail", "/", &home],
    )
    .await
    .map(|out| parse_df(&String::from_utf8_lossy(&out.stdout)))
    .unwrap_or_default()
}

/// Bytes used under each existing directory, as `du` counts them.
pub async fn usage(paths: &[&Path]) -> u64 {
    let existing: Vec<String> = paths
        .iter()
        .filter(|path| path.exists())
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    if existing.is_empty() {
        return 0;
    }
    let mut args = vec!["-sbc"];
    args.extend(existing.iter().map(String::as_str));
    system::output("du", &args)
        .await
        .ok()
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .last()?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_system_identity() {
        assert_eq!(
            os_release_name("NAME=\"Arch\"\nPRETTY_NAME=\"Arch Linux\"\n").as_deref(),
            Some("Arch Linux")
        );
        let (cpu, cores) =
            cpu_model("processor\t: 0\nmodel name\t: Intel(R) Core(TM) i7\nprocessor\t: 1\n");
        assert_eq!((cpu.as_str(), cores), ("Intel(R) Core(TM) i7", 2));
        assert_eq!(mem_total("MemTotal:       16000000 kB\n"), 16_384_000_000);
    }

    #[test]
    fn names_graphics_adapters() {
        let lspci = concat!(
            "00:02.0 \"VGA compatible controller\" \"Intel Corporation\" \"Raptor Lake-P [UHD Graphics]\" -r04 \"ASUSTeK\" \"Device\"\n",
            "01:00.0 \"3D controller\" \"NVIDIA Corporation\" \"AD107M [GeForce RTX 4050 Max-Q / Mobile]\" -ra1 \"ASUSTeK\" \"Device\"\n",
            "00:14.0 \"USB controller\" \"Intel Corporation\" \"Alder Lake USB\" -r01 \"\" \"\"\n",
        );
        assert_eq!(
            gpus(lspci),
            [
                "Intel UHD Graphics",
                "NVIDIA GeForce RTX 4050 Max-Q / Mobile"
            ]
        );
    }

    #[test]
    fn counts_each_filesystem_once() {
        let df = "Filesystem Mounted Size Used Avail\n/dev/nvme0n1p2 / 100 40 60\n/dev/nvme0n1p2 /home 100 40 60\n";
        let volumes = parse_df(df);
        assert_eq!(volumes.len(), 1);
        assert_eq!((volumes[0].mount.as_str(), volumes[0].used), ("/", 40));
    }
}
