//! Emulators and ROMs. Console+ knows the common emulators (native or Flatpak), finds ROMs in
//! ROM folders, and adds each one it has an emulator for as a game (`emu-<hash>`).
//!
//! A ROM's console comes from the folder it sits in (`~/ROMs/gba/…`, EmuDeck's
//! `~/Emulation/roms/psx/…`), or else from an extension only one console uses. Dolphin's own
//! game folders count as ROM folders for GameCube and Wii.

use crate::{
    model::{Art, NewGame, Source},
    storage::ImportGame,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

pub struct Platform {
    pub id: &'static str,
    pub name: &'static str,
    /// Folder names that mean this console.
    aliases: &'static [&'static str],
    extensions: &'static [&'static str],
    /// Extensions that only this console uses, so they count outside its folder too.
    unique: &'static [&'static str],
}

pub const PLATFORMS: &[Platform] = &[
    Platform {
        id: "nes",
        name: "NES",
        aliases: &["nes", "famicom"],
        extensions: &["nes", "unf", "fds", "zip"],
        unique: &["nes", "fds"],
    },
    Platform {
        id: "snes",
        name: "Super Nintendo",
        aliases: &["snes", "sfc", "superfamicom"],
        extensions: &["sfc", "smc", "zip"],
        unique: &["sfc", "smc"],
    },
    Platform {
        id: "n64",
        name: "Nintendo 64",
        aliases: &["n64"],
        extensions: &["n64", "z64", "v64", "zip"],
        unique: &["n64", "z64", "v64"],
    },
    Platform {
        id: "gb",
        name: "Game Boy",
        aliases: &["gb", "gameboy"],
        extensions: &["gb", "zip"],
        unique: &["gb"],
    },
    Platform {
        id: "gbc",
        name: "Game Boy Color",
        aliases: &["gbc", "gameboycolor"],
        extensions: &["gbc", "zip"],
        unique: &["gbc"],
    },
    Platform {
        id: "gba",
        name: "Game Boy Advance",
        aliases: &["gba", "gameboyadvance"],
        extensions: &["gba", "zip"],
        unique: &["gba"],
    },
    Platform {
        id: "nds",
        name: "Nintendo DS",
        aliases: &["nds", "ds"],
        extensions: &["nds", "zip"],
        unique: &["nds"],
    },
    Platform {
        id: "3ds",
        name: "Nintendo 3DS",
        aliases: &["3ds", "n3ds"],
        extensions: &["3ds", "cci", "cxi", "3dsx"],
        unique: &["3ds", "cci", "cxi", "3dsx"],
    },
    Platform {
        id: "gamecube",
        name: "GameCube",
        aliases: &["gc", "gamecube", "ngc"],
        extensions: &["iso", "gcm", "rvz", "gcz", "ciso"],
        unique: &["gcm"],
    },
    Platform {
        id: "wii",
        name: "Wii",
        aliases: &["wii"],
        extensions: &["wbfs", "rvz", "iso", "wia"],
        unique: &["wbfs", "wia"],
    },
    Platform {
        id: "wiiu",
        name: "Wii U",
        aliases: &["wiiu"],
        extensions: &["wua", "wud", "wux", "rpx"],
        unique: &["wua", "wud", "wux"],
    },
    Platform {
        id: "switch",
        name: "Switch",
        aliases: &["switch", "nsw"],
        extensions: &["nsp", "xci"],
        unique: &["nsp", "xci"],
    },
    Platform {
        id: "psx",
        name: "PlayStation",
        aliases: &["psx", "ps1", "playstation"],
        extensions: &["m3u", "cue", "chd", "pbp", "ecm"],
        unique: &[],
    },
    Platform {
        id: "ps2",
        name: "PlayStation 2",
        aliases: &["ps2", "playstation2"],
        extensions: &["iso", "chd", "cso", "gz"],
        unique: &[],
    },
    Platform {
        id: "psp",
        name: "PSP",
        aliases: &["psp"],
        extensions: &["iso", "cso", "pbp", "chd"],
        unique: &[],
    },
    Platform {
        id: "ps3",
        name: "PlayStation 3",
        aliases: &["ps3", "playstation3"],
        extensions: &[],
        unique: &[],
    },
    Platform {
        id: "megadrive",
        name: "Mega Drive",
        aliases: &["megadrive", "genesis", "md"],
        extensions: &["md", "gen", "smd", "bin", "zip"],
        unique: &["md", "gen", "smd"],
    },
    // Dolphin's own game folders hold either console; Dolphin tells them apart.
    Platform {
        id: "gcwii",
        name: "GameCube / Wii",
        aliases: &[],
        extensions: &["iso", "gcm", "rvz", "gcz", "ciso", "wbfs", "wia"],
        unique: &[],
    },
];

pub fn platform(id: &str) -> Option<&'static Platform> {
    PLATFORMS.iter().find(|platform| platform.id == id)
}

fn platform_for_folder(name: &str) -> Option<&'static Platform> {
    let name = name.to_ascii_lowercase().replace([' ', '_', '-'], "");
    PLATFORMS
        .iter()
        .find(|platform| platform.aliases.iter().any(|alias| *alias == name))
}

pub struct Emulator {
    pub id: &'static str,
    pub name: &'static str,
    executables: &'static [&'static str],
    flatpak: &'static [&'static str],
    /// Consoles it plays directly (RetroArch's come from its cores).
    platforms: &'static [&'static str],
    /// Arguments before the ROM.
    args: &'static [&'static str],
}

pub const EMULATORS: &[Emulator] = &[
    Emulator {
        id: "dolphin",
        name: "Dolphin",
        executables: &["dolphin-emu"],
        flatpak: &["org.DolphinEmu.dolphin-emu"],
        platforms: &["gamecube", "wii", "gcwii"],
        args: &["-b", "-e"],
    },
    Emulator {
        id: "duckstation",
        name: "DuckStation",
        executables: &["duckstation-qt"],
        flatpak: &["org.duckstation.DuckStation"],
        platforms: &["psx"],
        args: &["-batch", "-fullscreen", "--"],
    },
    Emulator {
        id: "pcsx2",
        name: "PCSX2",
        executables: &["pcsx2-qt", "pcsx2"],
        flatpak: &["net.pcsx2.PCSX2"],
        platforms: &["ps2"],
        args: &["-batch", "-nogui", "-fullscreen", "--"],
    },
    Emulator {
        id: "ppsspp",
        name: "PPSSPP",
        executables: &["PPSSPPSDL", "ppsspp", "PPSSPPQt"],
        flatpak: &["org.ppsspp.PPSSPP"],
        platforms: &["psp"],
        args: &["--fullscreen"],
    },
    Emulator {
        id: "rpcs3",
        name: "RPCS3",
        executables: &["rpcs3"],
        flatpak: &["net.rpcs3.RPCS3"],
        platforms: &["ps3"],
        args: &["--no-gui"],
    },
    Emulator {
        id: "ryujinx",
        name: "Ryujinx",
        executables: &["ryujinx", "Ryujinx"],
        flatpak: &["io.github.ryubing.Ryujinx", "org.ryujinx.Ryujinx"],
        platforms: &["switch"],
        args: &["--fullscreen"],
    },
    Emulator {
        id: "cemu",
        name: "Cemu",
        executables: &["cemu", "Cemu"],
        flatpak: &["info.cemu.Cemu"],
        platforms: &["wiiu"],
        args: &["-f", "-g"],
    },
    Emulator {
        id: "melonds",
        name: "melonDS",
        executables: &["melonDS"],
        flatpak: &["net.kuribo64.melonDS"],
        platforms: &["nds"],
        args: &["-f"],
    },
    Emulator {
        id: "mgba",
        name: "mGBA",
        executables: &["mgba-qt"],
        flatpak: &["io.mgba.mGBA"],
        platforms: &["gba", "gb", "gbc"],
        args: &["-f"],
    },
    Emulator {
        id: "azahar",
        name: "Azahar",
        executables: &["azahar"],
        flatpak: &["org.azahar_emu.Azahar"],
        platforms: &["3ds"],
        args: &["-f"],
    },
    Emulator {
        id: "retroarch",
        name: "RetroArch",
        executables: &["retroarch"],
        flatpak: &["org.libretro.RetroArch"],
        platforms: &[],
        args: &["-f"],
    },
];

/// RetroArch cores per console, best first.
const CORES: &[(&str, &[&str])] = &[
    ("nes", &["mesen", "nestopia", "fceumm"]),
    ("snes", &["snes9x", "bsnes"]),
    ("n64", &["mupen64plus_next", "parallel_n64"]),
    ("gb", &["gambatte", "sameboy", "mgba"]),
    ("gbc", &["gambatte", "sameboy", "mgba"]),
    ("gba", &["mgba", "vba_next"]),
    ("nds", &["melondsds", "melonds", "desmume"]),
    ("psx", &["swanstation", "mednafen_psx_hw", "pcsx_rearmed"]),
    ("psp", &["ppsspp"]),
    ("megadrive", &["genesis_plus_gx", "picodrive"]),
    ("gamecube", &["dolphin"]),
    ("wii", &["dolphin"]),
    ("gcwii", &["dolphin"]),
];

/// An emulator found on this computer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: &'static str,
    pub name: &'static str,
    /// The words that start it.
    pub command: Vec<String>,
    /// The Flatpak app ID, when it is one (it may need permission to read ROM folders).
    pub flatpak: Option<String>,
    /// Consoles it can play here (RetroArch: the ones it has a core for).
    pub platforms: Vec<&'static str>,
    #[serde(skip)]
    cores: BTreeMap<&'static str, PathBuf>,
}

/// Where to look; tests point these at a temporary tree.
pub struct Places {
    pub home: PathBuf,
    pub path: Vec<PathBuf>,
    /// Flatpak installations' `app` folders.
    pub flatpak_apps: Vec<PathBuf>,
    pub core_dirs: Vec<PathBuf>,
}

impl Places {
    pub fn system(home: &Path, data_home: &Path) -> Self {
        let path = std::env::var_os("PATH").unwrap_or_else(|| "/usr/local/bin:/usr/bin".into());
        Self {
            home: home.to_path_buf(),
            path: std::env::split_paths(&path).collect(),
            flatpak_apps: vec![
                PathBuf::from("/var/lib/flatpak/app"),
                data_home.join("flatpak/app"),
            ],
            core_dirs: vec![
                PathBuf::from("/usr/lib/libretro"),
                PathBuf::from("/usr/lib64/libretro"),
                home.join(".config/retroarch/cores"),
            ],
        }
    }
}

fn find_executable(places: &Places, names: &[&str]) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    names.iter().find_map(|name| {
        places.path.iter().map(|dir| dir.join(name)).find(|path| {
            path.metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
    })
}

fn find_flatpak(places: &Places, ids: &[&str]) -> Option<String> {
    ids.iter()
        .find(|id| {
            places
                .flatpak_apps
                .iter()
                .any(|apps| apps.join(id).join("current").exists())
        })
        .map(|id| (*id).to_owned())
}

fn find_cores(dirs: &[PathBuf]) -> BTreeMap<&'static str, PathBuf> {
    let mut found = BTreeMap::new();
    for (platform, cores) in CORES {
        let core = cores.iter().find_map(|core| {
            dirs.iter()
                .map(|dir| dir.join(format!("{core}_libretro.so")))
                .find(|path| path.is_file())
        });
        if let Some(core) = core {
            found.insert(*platform, core);
        }
    }
    found
}

/// The emulators installed here, native ones before Flatpaks of the same emulator.
pub fn installed(places: &Places) -> Vec<Installed> {
    let mut list = Vec::new();
    for emulator in EMULATORS {
        let (command, flatpak, core_dirs) =
            if let Some(path) = find_executable(places, emulator.executables) {
                (
                    vec![path.to_string_lossy().into_owned()],
                    None,
                    places.core_dirs.clone(),
                )
            } else if let Some(id) = find_flatpak(places, emulator.flatpak) {
                let cores = vec![places
                    .home
                    .join(format!(".var/app/{id}/config/retroarch/cores"))];
                (
                    vec!["flatpak".into(), "run".into(), id.clone()],
                    Some(id),
                    cores,
                )
            } else {
                continue;
            };
        let cores = if emulator.id == "retroarch" {
            find_cores(&core_dirs)
        } else {
            BTreeMap::new()
        };
        let platforms = if emulator.id == "retroarch" {
            cores.keys().copied().collect()
        } else {
            emulator.platforms.to_vec()
        };
        list.push(Installed {
            id: emulator.id,
            name: emulator.name,
            command,
            flatpak,
            platforms,
            cores,
        });
    }
    list
}

/// The emulator for a console: the user's choice if it's installed and plays it, else the
/// first installed one that does (standalone emulators before RetroArch).
pub fn choose<'a>(
    installed: &'a [Installed],
    platform: &str,
    preferred: Option<&str>,
) -> Option<&'a Installed> {
    let plays = |emulator: &&Installed| emulator.platforms.contains(&platform);
    preferred
        .and_then(|id| {
            installed
                .iter()
                .filter(plays)
                .find(|emulator| emulator.id == id)
        })
        .or_else(|| installed.iter().find(plays))
}

/// The command line that plays `rom` on `platform` in `emulator`.
pub fn command(emulator: &Installed, platform: &str, rom: &Path) -> Option<Vec<String>> {
    let spec = EMULATORS.iter().find(|spec| spec.id == emulator.id)?;
    let mut argv = emulator.command.clone();
    argv.extend(spec.args.iter().map(|arg| (*arg).to_owned()));
    if emulator.id == "retroarch" {
        argv.push("-L".into());
        argv.push(emulator.cores.get(platform)?.to_string_lossy().into_owned());
    }
    argv.push(rom.to_string_lossy().into_owned());
    Some(argv)
}

/// A game title from a ROM file name: no extension, tags like "(USA)" or "[!]", or
/// separators.
pub fn clean_title(file_name: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_owned());
    let mut out = String::new();
    let mut depth = 0usize;
    for c in stem.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            '_' if depth == 0 => out.push(' '),
            c if depth == 0 => out.push(c),
            _ => (),
        }
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    let title = words.join(" ");
    let title = title.trim_end_matches([' ', '-', ',']).to_owned();
    if title.is_empty() {
        stem
    } else {
        title
    }
}

/// A stable ID for a ROM path (FNV-1a, so it never changes between builds).
pub fn rom_id(path: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("emu-{hash:016x}")
}

#[derive(Debug, PartialEq)]
pub struct Rom {
    pub path: PathBuf,
    pub platform: &'static str,
}

const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 4;

/// Finds ROMs under `root`. `hint` is the console the folder belongs to, when known.
pub fn scan(root: &Path, hint: Option<&'static Platform>, found: &mut Vec<Rom>) {
    let mut seen = 0usize;
    walk(root, hint, 0, &mut seen, found);
}

fn walk(
    dir: &Path,
    hint: Option<&'static Platform>,
    depth: usize,
    seen: &mut usize,
    found: &mut Vec<Rom>,
) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        *seen += 1;
        if *seen > MAX_ENTRIES {
            return;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            dirs.push((entry.path(), name));
        } else if kind.is_file() || kind.is_symlink() {
            files.push(entry.path());
        }
    }
    // PlayStation 3 games are folders.
    if hint.is_some_and(|platform| platform.id == "ps3") {
        for (path, _) in &dirs {
            if path.join("PS3_GAME/USRDIR/EBOOT.BIN").is_file() {
                found.push(Rom {
                    path: path.clone(),
                    platform: "ps3",
                });
            }
        }
        return;
    }
    // Discs listed by a playlist or cue sheet are played through it.
    let mut listed: HashSet<PathBuf> = HashSet::new();
    for file in &files {
        let extension = extension(file);
        if extension == "m3u" || extension == "cue" {
            if let Ok(text) = std::fs::read_to_string(file) {
                for line in text.lines() {
                    let line = line.trim();
                    let name = if extension == "cue" {
                        line.strip_prefix("FILE ")
                            .and_then(|rest| rest.split('"').nth(1))
                            .unwrap_or("")
                    } else if line.starts_with('#') {
                        ""
                    } else {
                        line
                    };
                    if !name.is_empty() {
                        listed.insert(dir.join(name));
                    }
                }
            }
        }
    }
    files.sort();
    for file in files {
        if listed.contains(&file) {
            continue;
        }
        let extension = extension(&file);
        let platform = match hint {
            Some(platform) => platform
                .extensions
                .contains(&extension.as_str())
                .then_some(platform),
            None => PLATFORMS
                .iter()
                .find(|platform| platform.unique.contains(&extension.as_str())),
        };
        if let Some(platform) = platform {
            found.push(Rom {
                path: file,
                platform: platform.id,
            });
        }
    }
    for (path, name) in dirs {
        let hint = platform_for_folder(&name).or(hint);
        walk(&path, hint, depth + 1, seen, found);
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// The ROM folders to scan: the usual ones, Dolphin's game folders, `ROMs` on mounted drives,
/// and the user's own.
pub fn rom_folders(home: &Path, extra: &[String]) -> Vec<(PathBuf, Option<&'static Platform>)> {
    let mut folders: Vec<(PathBuf, Option<&'static Platform>)> = Vec::new();
    let mut push = |path: PathBuf, hint: Option<&'static Platform>| {
        if path.is_dir() && !folders.iter().any(|(known, _)| *known == path) {
            folders.push((path, hint));
        }
    };
    for relative in [
        "ROMs",
        "roms",
        "Roms",
        "Emulation/roms",
        "Games/ROMs",
        "Games/roms",
    ] {
        push(home.join(relative), None);
    }
    for folder in extra {
        let path = PathBuf::from(folder);
        if path.is_absolute() {
            let hint = path
                .file_name()
                .and_then(|name| platform_for_folder(&name.to_string_lossy()));
            push(path, hint);
        }
    }
    for path in dolphin_folders(home) {
        push(path, platform("gcwii"));
    }
    for mount in removable_mounts() {
        for name in ["ROMs", "roms", "Roms"] {
            push(mount.join(name), None);
        }
    }
    folders
}

/// ISOPath0… from Dolphin's settings (native and Flatpak).
fn dolphin_folders(home: &Path) -> Vec<PathBuf> {
    let files = [
        home.join(".config/dolphin-emu/Dolphin.ini"),
        home.join(".var/app/org.DolphinEmu.dolphin-emu/config/dolphin-emu/Dolphin.ini"),
    ];
    let mut folders = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if key.starts_with("ISOPath") && key != "ISOPaths" {
                let path = PathBuf::from(value.trim());
                if path.is_absolute() {
                    folders.push(path);
                }
            }
        }
    }
    folders
}

/// Removable drives mounted for this user (udisks puts them in /run/media/<user>).
fn removable_mounts() -> Vec<PathBuf> {
    let Ok(mounts) = std::fs::read_to_string("/proc/self/mounts") else {
        return Vec::new();
    };
    mounts
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(|path| PathBuf::from(path.replace("\\040", " ")))
        .filter(|path| path.starts_with("/run/media/") || path.starts_with("/media/"))
        .collect()
}

/// Games for every ROM an installed emulator plays.
pub fn list(
    home: &Path,
    installed: &[Installed],
    extra_folders: &[String],
    choices: &BTreeMap<String, String>,
) -> Vec<ImportGame> {
    let mut roms = Vec::new();
    for (folder, hint) in rom_folders(home, extra_folders) {
        scan(&folder, hint, &mut roms);
    }
    let mut games = Vec::new();
    let mut ids = HashSet::new();
    for rom in roms {
        let Some(emulator) = choose(
            installed,
            rom.platform,
            choices.get(rom.platform).map(String::as_str),
        ) else {
            continue;
        };
        let Some(argv) = command(emulator, rom.platform, &rom.path) else {
            continue;
        };
        let Ok(launch_cmd) = shlex::try_join(argv.iter().map(String::as_str)) else {
            continue;
        };
        let id = rom_id(&rom.path);
        if !ids.insert(id.clone()) {
            continue;
        }
        let file_name = rom
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        games.push(ImportGame {
            id,
            data: NewGame {
                title: clean_title(&file_name),
                source: Source::Emulator,
                launch_cmd,
                art: Art::default(),
                platform: Some(rom.platform.into()),
                emulator_id: Some(emulator.id.into()),
                rom_path: Some(rom.path.to_string_lossy().into_owned()),
                ..NewGame::default()
            },
            elapsed_ms: 0,
        });
    }
    games
}

/// Whether a Flatpak emulator can already read `folder`, from `flatpak info --show-permissions`
/// output.
pub fn flatpak_can_read(permissions: &str, folder: &Path, home: &Path) -> bool {
    let Some(line) = permissions
        .lines()
        .find_map(|line| line.trim().strip_prefix("filesystems="))
    else {
        return false;
    };
    line.split(';')
        .filter(|entry| !entry.is_empty())
        .any(|entry| {
            let path = entry.split(':').next().unwrap_or(entry);
            match path {
                "host" | "host-os" => true,
                "home" | "~" => folder.starts_with(home),
                other => {
                    let expanded = if let Some(rest) = other.strip_prefix("~/") {
                        home.join(rest)
                    } else if other.starts_with('/') {
                        PathBuf::from(other)
                    } else if let Some(rest) = other.strip_prefix("xdg-") {
                        // xdg-download, xdg-documents… only the common ones.
                        match rest.split('/').next() {
                            Some("download") => home.join("Downloads"),
                            Some("documents") => home.join("Documents"),
                            _ => return false,
                        }
                    } else {
                        return false;
                    };
                    folder.starts_with(expanded)
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_titles_and_hashes_paths() {
        assert_eq!(
            clean_title("Metroid Fusion (USA, Europe) [!].gba"),
            "Metroid Fusion"
        );
        assert_eq!(
            clean_title("Final_Fantasy_VII_(Disc 1).cue"),
            "Final Fantasy VII"
        );
        assert_eq!(
            clean_title("Crash Bandicoot (USA) (Rev 1).chd"),
            "Crash Bandicoot"
        );
        assert_eq!(clean_title("(Prototype).nes"), "(Prototype)");
        let a = rom_id(Path::new("/home/u/ROMs/gba/a.gba"));
        assert_eq!(a, rom_id(Path::new("/home/u/ROMs/gba/a.gba")));
        assert_ne!(a, rom_id(Path::new("/home/u/ROMs/gba/b.gba")));
        assert_eq!(rom_id(Path::new("")), "emu-cbf29ce484222325");
    }

    fn touch(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn scans_rom_folders() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        touch(&r.join("gba/Metroid Fusion (USA).gba"), "");
        touch(&r.join("gba/readme.txt"), "");
        touch(
            &r.join("psx/FF7/Final Fantasy VII.m3u"),
            "FF7 (Disc 1).cue\nFF7 (Disc 2).cue\n",
        );
        touch(
            &r.join("psx/FF7/FF7 (Disc 1).cue"),
            "FILE \"FF7 (Disc 1).bin\" BINARY\n",
        );
        touch(&r.join("psx/FF7/FF7 (Disc 1).bin"), "");
        touch(
            &r.join("psx/FF7/FF7 (Disc 2).cue"),
            "FILE \"FF7 (Disc 2).bin\" BINARY\n",
        );
        touch(&r.join("psx/Crash.cue"), "FILE \"Crash.bin\" BINARY\n");
        touch(&r.join("psx/Crash.bin"), "");
        touch(&r.join("ps2/God of War.iso"), "");
        touch(&r.join("misc/Zelda.sfc"), "");
        touch(&r.join("misc/Unknown.iso"), "");
        touch(&r.join("ps3/Demons Souls/PS3_GAME/USRDIR/EBOOT.BIN"), "");
        touch(&r.join("ps3/Not a game/file.txt"), "");
        let mut found = Vec::new();
        scan(r, None, &mut found);
        let mut names: Vec<(String, &str)> = found
            .iter()
            .map(|rom| {
                (
                    rom.path
                        .strip_prefix(r)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    rom.platform,
                )
            })
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                ("gba/Metroid Fusion (USA).gba".to_owned(), "gba"),
                ("misc/Zelda.sfc".to_owned(), "snes"),
                ("ps2/God of War.iso".to_owned(), "ps2"),
                ("ps3/Demons Souls".to_owned(), "ps3"),
                ("psx/Crash.cue".to_owned(), "psx"),
                ("psx/FF7/Final Fantasy VII.m3u".to_owned(), "psx"),
            ]
        );
    }

    #[test]
    fn finds_emulators_and_builds_commands() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let bin = r.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for name in ["mgba-qt", "retroarch"] {
            std::fs::write(bin.join(name), "").unwrap();
            std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755))
                .unwrap();
        }
        let cores = r.join("cores");
        std::fs::create_dir_all(&cores).unwrap();
        std::fs::write(cores.join("snes9x_libretro.so"), "").unwrap();
        std::fs::write(cores.join("mgba_libretro.so"), "").unwrap();
        std::fs::create_dir_all(r.join("flatpak/app/org.DolphinEmu.dolphin-emu/current")).unwrap();
        let places = Places {
            home: r.join("home"),
            path: vec![bin.clone()],
            flatpak_apps: vec![r.join("flatpak/app")],
            core_dirs: vec![cores.clone()],
        };
        let found = installed(&places);
        let ids: Vec<_> = found.iter().map(|emulator| emulator.id).collect();
        assert_eq!(ids, ["dolphin", "mgba", "retroarch"]);
        let retroarch = found.iter().find(|e| e.id == "retroarch").unwrap();
        assert_eq!(retroarch.platforms, ["gb", "gba", "gbc", "snes"]);
        // Standalone first; the user's choice wins where it can play the console.
        assert_eq!(choose(&found, "gba", None).unwrap().id, "mgba");
        assert_eq!(
            choose(&found, "gba", Some("retroarch")).unwrap().id,
            "retroarch"
        );
        assert_eq!(choose(&found, "gba", Some("dolphin")).unwrap().id, "mgba");
        assert!(choose(&found, "ps2", None).is_none());
        let rom = Path::new("/r/Zelda (USA).sfc");
        assert_eq!(
            command(retroarch, "snes", rom).unwrap(),
            [
                bin.join("retroarch").to_string_lossy().as_ref(),
                "-f",
                "-L",
                cores.join("snes9x_libretro.so").to_string_lossy().as_ref(),
                "/r/Zelda (USA).sfc"
            ]
        );
        let dolphin = found.iter().find(|e| e.id == "dolphin").unwrap();
        assert_eq!(
            dolphin.flatpak.as_deref(),
            Some("org.DolphinEmu.dolphin-emu")
        );
        assert_eq!(
            command(dolphin, "gcwii", Path::new("/g/Melee.rvz")).unwrap(),
            [
                "flatpak",
                "run",
                "org.DolphinEmu.dolphin-emu",
                "-b",
                "-e",
                "/g/Melee.rvz"
            ]
        );
    }

    #[test]
    fn imports_roms_from_the_home_folder() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let bin = root.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("mgba-qt"), "").unwrap();
        std::fs::set_permissions(bin.join("mgba-qt"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        touch(&home.join("ROMs/gba/Golden Sun (USA, Europe).gba"), "");
        touch(&home.join("ROMs/ps2/Okami.iso"), "");
        let places = Places {
            home: home.clone(),
            path: vec![bin.clone()],
            flatpak_apps: Vec::new(),
            core_dirs: Vec::new(),
        };
        let found = installed(&places);
        let games = list(&home, &found, &[], &BTreeMap::new());
        // No PlayStation 2 emulator here, so only the GBA game.
        assert_eq!(games.len(), 1);
        let game = &games[0];
        let rom = home.join("ROMs/gba/Golden Sun (USA, Europe).gba");
        assert_eq!(game.id, rom_id(&rom));
        assert_eq!(game.data.title, "Golden Sun");
        assert_eq!(game.data.platform.as_deref(), Some("gba"));
        assert_eq!(game.data.emulator_id.as_deref(), Some("mgba"));
        assert_eq!(
            shlex::split(&game.data.launch_cmd).unwrap(),
            [
                bin.join("mgba-qt").to_string_lossy().into_owned(),
                "-f".into(),
                rom.to_string_lossy().into_owned()
            ]
        );
    }

    #[test]
    fn reads_flatpak_permissions() {
        let home = Path::new("/home/u");
        let folder = Path::new("/home/u/ROMs/gc");
        assert!(flatpak_can_read(
            "[Context]\nfilesystems=home;xdg-run/pipewire-0;\n",
            folder,
            home
        ));
        assert!(flatpak_can_read(
            "[Context]\nfilesystems=~/ROMs:ro;\n",
            folder,
            home
        ));
        assert!(!flatpak_can_read(
            "[Context]\nfilesystems=xdg-run/pipewire-0;~/Games;\n",
            folder,
            home
        ));
        assert!(flatpak_can_read(
            "[Context]\nfilesystems=host;\n",
            Path::new("/mnt/x"),
            home
        ));
        assert!(!flatpak_can_read(
            "[Context]\nshared=network;\n",
            folder,
            home
        ));
    }
}
