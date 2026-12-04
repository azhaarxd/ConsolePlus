//! One-time move of data saved under the launcher's former name (PlayDeck) to Console+.

use std::fs;
use std::io;
use std::path::Path;

/// Folder names used before the rename, paired with their current names.
const LEGACY_DIRECTORIES: [(&str, &str); 2] = [
    ("playdeck", "consoleplus"),
    // WebKit keeps localStorage and caches in a folder named after the Tauri identifier.
    ("com.playdeck.launcher", "com.consoleplus.launcher"),
];

/// The SQLite database and the files SQLite keeps beside it in WAL mode.
const LEGACY_DATABASE: [(&str, &str); 3] = [
    ("playdeck.sqlite3", "consoleplus.sqlite3"),
    ("playdeck.sqlite3-wal", "consoleplus.sqlite3-wal"),
    ("playdeck.sqlite3-shm", "consoleplus.sqlite3-shm"),
];

/// True while a process started from the former `playdeck` executable is running.
pub fn legacy_process_running() -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry.file_name().to_str().is_some_and(|name| name.bytes().all(|b| b.is_ascii_digit()))
            && fs::read_to_string(entry.path().join("comm")).is_ok_and(|comm| comm.trim() == "playdeck")
    })
}

/// Whether any base folder still holds data under the former name.
pub fn legacy_data_present(bases: &[&Path]) -> bool {
    bases.iter().any(|base| {
        LEGACY_DIRECTORIES
            .iter()
            .any(|(old, new)| base.join(old).is_dir() && !base.join(new).exists())
    })
}

/// Moves each legacy folder to its new name when the new one does not exist yet, then renames
/// the database inside the data folder. Returns the paths that were moved.
pub fn migrate(data_home: &Path, bases: &[&Path]) -> io::Result<Vec<String>> {
    let mut moved = Vec::new();
    for base in bases {
        for (old, new) in LEGACY_DIRECTORIES {
            let (from, to) = (base.join(old), base.join(new));
            if from.is_dir() && !from.is_symlink() && !to.exists() {
                fs::rename(&from, &to)?;
                moved.push(format!("{} -> {}", from.display(), to.display()));
            }
        }
    }
    let data = data_home.join("consoleplus");
    if data.join(LEGACY_DATABASE[0].0).is_file() && !data.join(LEGACY_DATABASE[0].1).exists() {
        for (old, new) in LEGACY_DATABASE {
            let from = data.join(old);
            if from.is_file() {
                fs::rename(&from, data.join(new))?;
                moved.push(format!("{} -> {new}", from.display()));
            }
        }
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_folders_and_database_once() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("share");
        let config = root.path().join("config");
        fs::create_dir_all(data.join("playdeck")).unwrap();
        fs::create_dir_all(data.join("com.playdeck.launcher/localstorage")).unwrap();
        fs::create_dir_all(config.join("playdeck")).unwrap();
        fs::write(data.join("playdeck/playdeck.sqlite3"), b"db").unwrap();
        fs::write(data.join("playdeck/playdeck.sqlite3-wal"), b"wal").unwrap();
        fs::write(data.join("playdeck/before-move.sqlite3"), b"backup").unwrap();
        fs::write(config.join("playdeck/controller-address"), b"AA").unwrap();

        let bases = [data.as_path(), config.as_path()];
        assert!(legacy_data_present(&bases));
        assert_eq!(migrate(&data, &bases).unwrap().len(), 5);

        assert_eq!(fs::read(data.join("consoleplus/consoleplus.sqlite3")).unwrap(), b"db");
        assert_eq!(fs::read(data.join("consoleplus/consoleplus.sqlite3-wal")).unwrap(), b"wal");
        assert!(data.join("consoleplus/before-move.sqlite3").is_file());
        assert!(data.join("com.consoleplus.launcher/localstorage").is_dir());
        assert_eq!(fs::read(config.join("consoleplus/controller-address")).unwrap(), b"AA");
        assert!(!data.join("playdeck").exists());
        assert!(!legacy_data_present(&bases));
        assert!(migrate(&data, &bases).unwrap().is_empty());
    }

    #[test]
    fn keeps_existing_new_folders() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("playdeck")).unwrap();
        fs::create_dir_all(root.path().join("consoleplus")).unwrap();
        fs::write(root.path().join("consoleplus/consoleplus.sqlite3"), b"new").unwrap();
        fs::write(root.path().join("playdeck/playdeck.sqlite3"), b"old").unwrap();

        assert!(migrate(root.path(), &[root.path()]).unwrap().is_empty());
        assert_eq!(fs::read(root.path().join("consoleplus/consoleplus.sqlite3")).unwrap(), b"new");
        assert!(root.path().join("playdeck/playdeck.sqlite3").is_file());
    }
}
