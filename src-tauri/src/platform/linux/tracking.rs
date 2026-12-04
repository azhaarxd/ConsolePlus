//! Following a launch: which windows belong to it, and when it has ended.
//!
//! Console+ starts every game and app in its own systemd user unit. Most programs stay in
//! that unit's cgroup, but some move elsewhere, so each launch records how it is followed.

use crate::{compositor::valid_hypr_address, system};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Tracking {
    /// Windows come from processes in the launch's unit.
    #[default]
    Cgroup,
    /// `flatpak run` moves the sandbox into `app-flatpak-<app>-<instance>.scope`. Systemd
    /// keeps following the unit's main process, so the unit still ends with the app, but its
    /// windows are found through the Flatpak instance whose `pid` is that main process.
    FlatpakInstance { app_id: String },
    /// The command hands the game to a program that is already running (a Steam client, for
    /// example), so the unit can end long before the game does. Windows are matched by class,
    /// where a trailing `*` matches a prefix, and the launch ends once they have all closed.
    WindowClass { class: String },
}

impl Tracking {
    /// How to follow `argv`, the command as it will run before any wrapper is added.
    pub fn for_command(argv: &[String]) -> Self {
        flatpak_app_id(argv).map_or(Self::Cgroup, |app_id| Self::FlatpakInstance { app_id })
    }

    /// Whether the unit can end while the game carries on.
    pub fn hands_off(&self) -> bool {
        matches!(self, Self::WindowClass { .. })
    }
}

/// The application ID in a `flatpak run` command line.
pub fn flatpak_app_id(argv: &[String]) -> Option<String> {
    let (program, args) = argv.split_first()?;
    if Path::new(program).file_name()? != "flatpak" {
        return None;
    }
    let mut operands = args
        .iter()
        .map(String::as_str)
        .filter(|arg| !arg.starts_with('-'));
    if operands.next()? != "run" {
        return None;
    }
    // Options can take their value as a separate word (`--command sh`), so take the first
    // operand that is a valid ref: `org.app.Id`, `org.app.Id//branch` or `app/org.app.Id/arch/branch`.
    operands.find_map(|operand| {
        let id = operand
            .strip_prefix("app/")
            .unwrap_or(operand)
            .split('/')
            .next()?;
        valid_app_id(id).then(|| id.to_string())
    })
}

/// Flatpak's rule: at least three dot-separated elements of letters, digits, `_` and `-`,
/// none of which starts with a digit.
fn valid_app_id(id: &str) -> bool {
    id.len() <= 255
        && id.split('.').count() >= 3
        && id.split('.').all(|element| {
            element
                .bytes()
                .next()
                .is_some_and(|first| !first.is_ascii_digit())
                && element
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        })
}

fn cgroup_parts(cgroup: &str) -> impl Iterator<Item = &str> {
    cgroup.lines().flat_map(|line| line.split('/'))
}

/// Whether a process with this `/proc/<pid>/cgroup` content runs in `unit`.
pub fn in_unit(cgroup: &str, unit: &str) -> bool {
    cgroup_parts(cgroup).any(|part| part == unit)
}

/// The application and instance of a Flatpak sandbox scope, such as
/// `app-flatpak-org.DolphinEmu.dolphin\x2demu-3613995609.scope`.
pub fn flatpak_scope(cgroup: &str) -> Option<(String, String)> {
    cgroup_parts(cgroup).find_map(|part| {
        let name = part.strip_prefix("app-flatpak-")?.strip_suffix(".scope")?;
        let name = unescape_unit_name(name);
        let (app, instance) = name.rsplit_once('-')?;
        (!app.is_empty() && !instance.is_empty() && instance.bytes().all(|b| b.is_ascii_digit()))
            .then(|| (app.to_string(), instance.to_string()))
    })
}

/// Reverses systemd's `\xNN` escaping in unit names.
fn unescape_unit_name(name: &str) -> String {
    let bytes = name.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && bytes.get(index + 1) == Some(&b'x') {
            if let Some(byte) = name
                .get(index + 2..index + 4)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            {
                out.push(byte);
                index += 4;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether a window class matches a `WindowClass` pattern, ignoring ASCII case.
pub fn class_matches(pattern: &str, class: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => {
            !prefix.is_empty()
                && class
                    .get(..prefix.len())
                    .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        }
        None => !pattern.is_empty() && class.eq_ignore_ascii_case(pattern),
    }
}

/// The Flatpak instance whose sandbox was started by `main_pid`, from the instance folders
/// Flatpak keeps in `$XDG_RUNTIME_DIR/.flatpak/<instance>/pid`.
pub fn flatpak_instance(runtime_dir: &Path, main_pid: u32) -> Option<String> {
    std::fs::read_dir(runtime_dir.join(".flatpak"))
        .ok()?
        .flatten()
        .find_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let pid: u32 = std::fs::read_to_string(entry.path().join("pid"))
                .ok()?
                .trim()
                .parse()
                .ok()?;
            (pid == main_pid).then_some(name)
        })
}

async fn unit_flatpak_instance(unit: &str) -> Option<String> {
    let out = system::output(
        "systemctl",
        &["--user", "show", "--property=MainPID", "--value", unit],
    )
    .await
    .ok()?;
    let pid: u32 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .ok()
        .filter(|pid| *pid > 0)?;
    flatpak_instance(&PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?), pid)
}

#[derive(Deserialize)]
struct Client {
    address: String,
    #[serde(default)]
    mapped: bool,
    #[serde(default)]
    pid: i64,
    #[serde(default)]
    class: String,
    #[serde(default, rename = "initialClass")]
    initial_class: String,
}

/// The addresses of the mapped windows that belong to the launch in `unit`.
pub async fn windows(unit: &str, tracking: &Tracking) -> Vec<String> {
    let Ok(out) = system::output("hyprctl", &["-j", "clients"]).await else {
        return Vec::new();
    };
    let Ok(clients) = serde_json::from_slice::<Vec<Client>>(&out.stdout) else {
        return Vec::new();
    };
    // Looked up once, and only when a window of the right Flatpak app exists. When the unit
    // has already gone (after a restart, say) any instance of that app is accepted.
    let mut instance: Option<Option<String>> = None;
    let mut found = Vec::new();
    for client in clients
        .into_iter()
        .filter(|client| client.mapped && valid_hypr_address(&client.address))
    {
        let belongs = match tracking {
            Tracking::WindowClass { class } => {
                class_matches(class, &client.class) || class_matches(class, &client.initial_class)
            }
            Tracking::Cgroup | Tracking::FlatpakInstance { .. } => {
                if client.pid <= 0 {
                    continue;
                }
                let Ok(cgroup) =
                    tokio::fs::read_to_string(format!("/proc/{}/cgroup", client.pid)).await
                else {
                    continue;
                };
                if in_unit(&cgroup, unit) {
                    true
                } else if let (Tracking::FlatpakInstance { app_id }, Some((app, id))) =
                    (tracking, flatpak_scope(&cgroup))
                {
                    if app != *app_id {
                        false
                    } else {
                        if instance.is_none() {
                            instance = Some(unit_flatpak_instance(unit).await);
                        }
                        instance
                            .as_ref()
                            .and_then(Option::as_deref)
                            .is_none_or(|expected| expected == id)
                    }
                } else {
                    false
                }
            }
        };
        if belongs {
            found.push(client.address);
        }
    }
    found
}

/// The first mapped window that belongs to the launch in `unit`.
pub async fn find_window(unit: &str, tracking: &Tracking) -> Option<String> {
    windows(unit, tracking).await.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(line: &str) -> Vec<String> {
        shlex::split(line).unwrap()
    }

    #[test]
    fn reads_the_app_from_flatpak_commands() {
        let id = |line: &str| flatpak_app_id(&argv(line));
        assert_eq!(
            id("flatpak run org.DolphinEmu.dolphin-emu").as_deref(),
            Some("org.DolphinEmu.dolphin-emu")
        );
        assert_eq!(
            id("/usr/bin/flatpak --user run --branch=stable com.spotify.Client --uri x").as_deref(),
            Some("com.spotify.Client")
        );
        assert_eq!(
            id("flatpak run --command sh org.chromium.Chromium -c true").as_deref(),
            Some("org.chromium.Chromium")
        );
        assert_eq!(
            id("flatpak run app/org.libretro.RetroArch/x86_64/stable").as_deref(),
            Some("org.libretro.RetroArch")
        );
        assert_eq!(
            id("flatpak run net.pcsx2.PCSX2//beta -batch").as_deref(),
            Some("net.pcsx2.PCSX2")
        );
        assert_eq!(id("flatpak install org.foo.Bar"), None);
        assert_eq!(id("flatpak run"), None);
        assert_eq!(id("flatpak run not-an-id"), None);
        assert_eq!(id("flatpak-spawn run org.foo.Bar"), None);
        assert_eq!(id("gamescope -- flatpak run org.foo.Bar"), None);
        assert_eq!(
            Tracking::for_command(&argv("wine game.exe")),
            Tracking::Cgroup
        );
        assert_eq!(
            Tracking::for_command(&argv("flatpak run org.foo.Bar")),
            Tracking::FlatpakInstance {
                app_id: "org.foo.Bar".into()
            }
        );
    }

    #[test]
    fn matches_units_and_flatpak_scopes() {
        let unit = "consoleplus-game-abc.service";
        let native = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/consoleplus-game-abc.service\n";
        assert!(in_unit(native, unit));
        assert!(!in_unit(native, "consoleplus-game-ab.service"));

        let sandbox = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-flatpak-org.DolphinEmu.dolphin\\x2demu-3613995609.scope\n";
        assert_eq!(
            flatpak_scope(sandbox),
            Some(("org.DolphinEmu.dolphin-emu".into(), "3613995609".into()))
        );
        assert_eq!(flatpak_scope(native), None);
        assert_eq!(
            flatpak_scope("0::/app.slice/app-flatpak-org.foo.Bar-x.scope"),
            None
        );
        assert_eq!(unescape_unit_name("a\\x2db\\x2"), "a-b\\x2");
    }

    #[test]
    fn matches_window_classes() {
        assert!(class_matches("steam_app_620", "steam_app_620"));
        assert!(class_matches("Steam_App_620", "steam_app_620"));
        assert!(!class_matches("steam_app_620", "steam_app_6200"));
        assert!(class_matches("steam_app_*", "steam_app_6200"));
        assert!(!class_matches("*", "anything"));
        assert!(!class_matches("", ""));
        assert!(!class_matches("steam_app_é*", "steam_app_"));
    }

    #[test]
    fn finds_the_flatpak_instance_started_by_a_unit() {
        let runtime = tempfile::tempdir().unwrap();
        let flatpak = runtime.path().join(".flatpak");
        for (name, pid) in [("111", "500"), ("222", "600\n"), ("333-private", "600")] {
            std::fs::create_dir_all(flatpak.join(name)).unwrap();
            std::fs::write(flatpak.join(name).join("pid"), pid).unwrap();
        }
        std::fs::create_dir_all(flatpak.join("org.foo.Bar")).unwrap();
        assert_eq!(
            flatpak_instance(runtime.path(), 600).as_deref(),
            Some("222")
        );
        assert_eq!(flatpak_instance(runtime.path(), 700), None);
        assert_eq!(flatpak_instance(&runtime.path().join("missing"), 600), None);
    }

    #[test]
    fn reads_journals_written_before_tracking_existed() {
        #[derive(Deserialize)]
        struct Journal {
            #[serde(default)]
            tracking: Tracking,
        }
        let old: Journal = serde_json::from_str(r#"{"id":"x"}"#).unwrap();
        assert_eq!(old.tracking, Tracking::Cgroup);
        let json = serde_json::to_string(&Tracking::FlatpakInstance {
            app_id: "org.foo.Bar".into(),
        })
        .unwrap();
        assert_eq!(json, r#"{"kind":"flatpakInstance","appId":"org.foo.Bar"}"#);
    }
}
