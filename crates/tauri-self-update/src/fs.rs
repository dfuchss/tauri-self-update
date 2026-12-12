//! File operations, the mutex lock and the clock the updater uses.
//!
//! Permission bits (`mode`) exist on Unix only. On Windows they are ignored: the updater's
//! files lie in the user's profile, whose folders pass on an access list that leaves other users
//! out.

use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// The file Cargo puts into every target folder.
#[cfg(not(target_os = "macos"))]
pub(crate) const CARGO_TARGET_MARKER: &str = "CACHEDIR.TAG";

/// Locks `mutex` even if a thread panicked while holding it, so one panic does not take every
/// later caller down with it.
pub(crate) fn lock_ignoring_poison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Wall clock in ms since the Unix epoch (0 before it).
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since_epoch| {
            u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Whether a Cargo target folder holds `executable`: a build from source, not the downloaded
/// release.
#[cfg(not(target_os = "macos"))]
pub(crate) fn in_cargo_target(executable: &Path) -> bool {
    executable
        .ancestors()
        .skip(1)
        .any(|folder| folder.join(CARGO_TARGET_MARKER).is_file())
}

/// Removes the file or folder tree at `path` (a symlink itself, not what it points to); a path
/// that is already gone counts as removed.
pub(crate) fn remove_if_present(path: &Path) -> io::Result<()> {
    let removed = match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(error) => Err(error),
    };
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Writes `bytes` to `path` with the permission bits `mode`, whatever the umask is, through the
/// temporary file `.<name>.tmp` next to it: a reader never sees half of it, and a crash leaves
/// the old file. Creates the missing folders of `path` and syncs the folder after the rename so
/// the new file survives a power loss.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let name = path
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    let temporary = path.with_file_name(format!(".{name}.tmp"));
    let written = write_and_sync(&temporary, bytes, mode)
        .and_then(|()| std::fs::rename(&temporary, path))
        .and_then(|()| sync_folder(folder));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Writes `bytes` to `path` with the permission bits `mode` and syncs it.
fn write_and_sync(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let mut file = open_with_mode(
        OpenOptions::new().write(true).create(true).truncate(true),
        path,
        mode,
    )?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Opens `path` with `options` and gives the file the permission bits `mode`, whatever the
/// umask is: also a file that existed with another mode, which opening leaves as it was.
#[cfg(unix)]
pub(crate) fn open_with_mode(
    options: &mut OpenOptions,
    path: &Path,
    mode: u32,
) -> io::Result<File> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};

    let file = options.mode(mode).open(path)?;
    file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    Ok(file)
}

/// Opens `path` with `options`; Windows has no permission bits.
#[cfg(not(unix))]
pub(crate) fn open_with_mode(
    options: &mut OpenOptions,
    path: &Path,
    _mode: u32,
) -> io::Result<File> {
    options.open(path)
}

/// Syncs `folder`, so a file just renamed or created in it is on disk.
#[cfg(unix)]
pub(crate) fn sync_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

/// Nothing to do: a folder cannot be opened as a file on Windows, and NTFS logs the change of
/// its entries itself.
#[cfg(not(unix))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the platforms share this signature; Unix can fail"
)]
pub(crate) fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODE: u32 = 0o640;

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn finds_the_cargo_target_folder_above_the_executable() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        std::fs::create_dir_all(target.join("release")).unwrap();
        std::fs::write(target.join(CARGO_TARGET_MARKER), "Signature").unwrap();
        assert!(in_cargo_target(&target.join("release/demo")));
        assert!(!in_cargo_target(&dir.path().join("Programs/demo")));
    }

    #[test]
    fn removes_files_and_trees_and_accepts_missing_paths() {
        let dir = tempfile::tempdir().unwrap();
        remove_if_present(&dir.path().join("missing")).unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "x").unwrap();
        remove_if_present(&file).unwrap();
        assert!(!file.exists());
        std::fs::create_dir_all(dir.path().join("tree/sub")).unwrap();
        remove_if_present(&dir.path().join("tree")).unwrap();
        assert!(!dir.path().join("tree").exists());
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt as _;

        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(unix)]
    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;

        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn writes_with_the_mode_into_new_folders_and_leaves_nothing_else() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("nested/file.json");
        write_atomically(&path, b"first", MODE).unwrap();
        write_atomically(&path, b"second", MODE).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        #[cfg(unix)]
        assert_eq!(mode(&path), MODE);
        let files = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(files, 1);
    }

    #[cfg(unix)]
    #[test]
    fn replaces_a_file_of_another_mode() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("file.json");
        std::fs::write(&path, "old").unwrap();
        set_mode(&path, 0o666);
        write_atomically(&path, b"new", 0o600).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn a_leftover_temporary_file_gets_the_mode() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("file.json");
        let leftover = root.path().join(".file.json.tmp");
        std::fs::write(&leftover, "left over by a crash").unwrap();
        #[cfg(unix)]
        set_mode(&leftover, 0o644);
        write_atomically(&path, b"new", MODE).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        #[cfg(unix)]
        assert_eq!(mode(&path), MODE);
        assert!(!leftover.exists());
    }

    #[test]
    fn a_failed_write_leaves_no_temporary_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("folder");
        std::fs::create_dir_all(path.join("inside")).unwrap();
        assert!(write_atomically(&path, b"text", MODE).is_err());
        let files = std::fs::read_dir(root.path()).unwrap().count();
        assert_eq!(files, 1);
    }
}
