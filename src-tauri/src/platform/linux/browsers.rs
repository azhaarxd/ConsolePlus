//! Finding the browsers installed on this system, in order of preference.

use crate::browser::{Browser, Engine, Widevine};
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

/// Where to look. Tests point these at a temporary tree.
pub struct Places {
    /// The file-system root, for install folders such as `/opt`.
    pub root: PathBuf,
    pub home: PathBuf,
    pub data_home: PathBuf,
    /// The folders of `$PATH`.
    pub path: Vec<PathBuf>,
    /// Flatpak installations: the system one, then the user's.
    pub flatpak: Vec<PathBuf>,
}

impl Places {
    pub fn system(home: &Path, data_home: &Path) -> Self {
        let path = std::env::var_os("PATH").unwrap_or_else(|| "/usr/local/bin:/usr/bin".into());
        Self {
            root: PathBuf::from("/"),
            home: home.to_path_buf(),
            data_home: data_home.to_path_buf(),
            path: std::env::split_paths(&path).collect(),
            flatpak: vec![PathBuf::from("/var/lib/flatpak"), data_home.join("flatpak")],
        }
    }
}

enum Install {
    /// Executables tried in order; `bundled` is below the root, `component` below home.
    Native {
        executables: &'static [&'static str],
        bundled: Option<&'static str>,
        component: Option<&'static str>,
    },
    /// `bundled` is below the app's `files`; `component` below `~/.var/app/<id>`.
    Flatpak {
        id: &'static str,
        bundled: Option<&'static str>,
        component: Option<&'static str>,
    },
}

struct Candidate {
    name: &'static str,
    engine: Engine,
    install: Install,
}

const fn native(
    name: &'static str,
    executables: &'static [&'static str],
    bundled: Option<&'static str>,
    component: Option<&'static str>,
) -> Candidate {
    Candidate {
        name,
        engine: Engine::Chromium,
        install: Install::Native {
            executables,
            bundled,
            component,
        },
    }
}

const fn flatpak(
    name: &'static str,
    id: &'static str,
    bundled: Option<&'static str>,
    component: Option<&'static str>,
) -> Candidate {
    Candidate {
        name,
        engine: Engine::Chromium,
        install: Install::Flatpak {
            id,
            bundled,
            component,
        },
    }
}

/// The Chromium Flatpak first (the Console+ default), then other Chromium-family browsers,
/// then Firefox.
const CANDIDATES: &[Candidate] = &[
    flatpak(
        "Chromium",
        "org.chromium.Chromium",
        None,
        Some("config/chromium/WidevineCdm"),
    ),
    native(
        "Chromium",
        &["chromium"],
        Some("usr/lib/chromium/WidevineCdm"),
        Some(".config/chromium/WidevineCdm"),
    ),
    native(
        "Google Chrome",
        &["google-chrome-stable", "google-chrome"],
        Some("opt/google/chrome/WidevineCdm"),
        None,
    ),
    native(
        "Brave",
        &["brave", "brave-browser"],
        None,
        Some(".config/BraveSoftware/Brave-Browser/WidevineCdm"),
    ),
    native(
        "Microsoft Edge",
        &["microsoft-edge-stable"],
        Some("opt/microsoft/msedge/WidevineCdm"),
        None,
    ),
    native(
        "Vivaldi",
        &["vivaldi-stable"],
        Some("opt/vivaldi/WidevineCdm"),
        Some(".config/vivaldi/WidevineCdm"),
    ),
    flatpak(
        "Google Chrome",
        "com.google.Chrome",
        Some("extra/WidevineCdm"),
        None,
    ),
    flatpak(
        "Brave",
        "com.brave.Browser",
        None,
        Some("config/BraveSoftware/Brave-Browser/WidevineCdm"),
    ),
    flatpak(
        "Microsoft Edge",
        "com.microsoft.Edge",
        Some("extra/WidevineCdm"),
        None,
    ),
    Candidate {
        name: "Firefox",
        engine: Engine::Firefox,
        install: Install::Native {
            executables: &["firefox"],
            bundled: None,
            component: None,
        },
    },
    Candidate {
        name: "Firefox",
        engine: Engine::Firefox,
        install: Install::Flatpak {
            id: "org.mozilla.firefox",
            bundled: None,
            component: None,
        },
    },
];

fn executable(places: &Places, name: &str) -> Option<PathBuf> {
    places.path.iter().map(|dir| dir.join(name)).find(|path| {
        std::fs::metadata(path)
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    })
}

fn widevine(engine: Engine, bundled: Option<PathBuf>, component: Option<PathBuf>) -> Widevine {
    if engine == Engine::Firefox {
        return Widevine::OnDemand;
    }
    if bundled.is_some_and(|path| path.is_dir()) {
        return Widevine::Bundled;
    }
    match component.filter(|path| path.is_dir()) {
        Some(path) => Widevine::Component(path),
        None => Widevine::Missing,
    }
}

/// The installed browsers, most preferred first.
pub fn installed(places: &Places) -> Vec<Browser> {
    let flatpak_command = executable(places, "flatpak");
    let mut found = Vec::new();
    for candidate in CANDIDATES {
        let browser = match &candidate.install {
            Install::Native {
                executables,
                bundled,
                component,
            } => {
                let Some((name, path)) = executables
                    .iter()
                    .find_map(|name| executable(places, name).map(|path| (*name, path)))
                else {
                    continue;
                };
                Browser {
                    id: name.to_string(),
                    name: candidate.name.into(),
                    engine: candidate.engine,
                    command: vec![path.to_string_lossy().into_owned()],
                    profile_root: places.data_home.join("consoleplus/web").join(name),
                    widevine: widevine(
                        candidate.engine,
                        bundled.map(|path| places.root.join(path)),
                        component.map(|path| places.home.join(path)),
                    ),
                }
            }
            Install::Flatpak {
                id,
                bundled,
                component,
            } => {
                let Some(flatpak) = &flatpak_command else {
                    continue;
                };
                let Some(files) = places
                    .flatpak
                    .iter()
                    .map(|install| install.join("app").join(id).join("current/active"))
                    .find(|active| active.is_dir())
                    .map(|active| active.join("files"))
                else {
                    continue;
                };
                let sandbox_home = places.home.join(".var/app").join(id);
                Browser {
                    id: id.to_string(),
                    name: candidate.name.into(),
                    engine: candidate.engine,
                    command: vec![
                        flatpak.to_string_lossy().into_owned(),
                        "run".into(),
                        id.to_string(),
                    ],
                    profile_root: sandbox_home.join("data/consoleplus-web"),
                    widevine: widevine(
                        candidate.engine,
                        bundled.map(|path| files.join(path)),
                        component.map(|path| sandbox_home.join(path)),
                    ),
                }
            }
        };
        if !found.iter().any(|known: &Browser| known.id == browser.id) {
            found.push(browser);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(dir: &Path, name: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn finds_browsers_in_preference_order() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let bin = root.join("usr/bin");
        let places = Places {
            root: root.to_path_buf(),
            home: root.join("home"),
            data_home: root.join("home/.local/share"),
            path: vec![bin.clone()],
            flatpak: vec![
                root.join("var/lib/flatpak"),
                root.join("home/.local/share/flatpak"),
            ],
        };
        assert!(installed(&places).is_empty());

        tool(&bin, "firefox");
        tool(&bin, "brave-browser");
        tool(&bin, "flatpak");
        // Not executable: ignored.
        std::fs::write(bin.join("google-chrome-stable"), "").unwrap();
        std::fs::create_dir_all(root.join("home/.config/BraveSoftware/Brave-Browser/WidevineCdm"))
            .unwrap();
        std::fs::create_dir_all(
            root.join("home/.local/share/flatpak/app/org.chromium.Chromium/current/active/files"),
        )
        .unwrap();

        let found = installed(&places);
        let ids: Vec<_> = found.iter().map(|browser| browser.id.as_str()).collect();
        assert_eq!(ids, ["org.chromium.Chromium", "brave-browser", "firefox"]);

        let chromium = &found[0];
        assert_eq!(chromium.command[1..], ["run", "org.chromium.Chromium"]);
        assert_eq!(
            chromium.profile_root,
            root.join("home/.var/app/org.chromium.Chromium/data/consoleplus-web")
        );
        assert_eq!(chromium.widevine, Widevine::Missing);

        let brave = &found[1];
        assert_eq!(brave.command, [bin.join("brave-browser").to_string_lossy()]);
        assert_eq!(
            brave.profile_root,
            root.join("home/.local/share/consoleplus/web/brave-browser")
        );
        assert!(matches!(brave.widevine, Widevine::Component(_)));

        assert_eq!(found[2].widevine, Widevine::OnDemand);
    }
}
