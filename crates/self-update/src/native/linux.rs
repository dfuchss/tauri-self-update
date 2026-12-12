//! Linux: the release is an `AppImage` or the plain binary, which replaces the running file of
//! the same kind in place (in any folder the user may write to, the file name is kept); the user
//! opens the app again after the swap.

mod appimage;

use std::path::{Path, PathBuf};

use appimage::{AppImageEnv, RunningFile};

use crate::assets::{Os, Packaging};
use crate::identity::AppIdentity;
use crate::location::{self, InstallLocation};
use crate::native::single_file::resolve_executable;
pub(crate) use crate::native::single_file::{
    NO_DOWNLOAD_REASON, helper_executable, prepare_update, processes_running_from, relaunch,
};

/// The operating system.
pub(crate) const OS: Os = Os::Linux;
/// The user opens the app again after the swap.
pub(crate) const RELAUNCHES_AFTER_SWAP: bool = false;
/// The `AppImage` or the binary is one file, which one rename replaces atomically.
pub(crate) const SWAPS_IN_ONE_RENAME: bool = true;

/// Whether the running app is the `AppImage` or the program file; a program that cannot find
/// itself counts as the program file (it cannot update itself anyway).
pub(crate) fn current_packaging() -> Packaging {
    AppImageEnv::from_env().map_or(Packaging::Executable, |env| packaging(&env.running_file()))
}

fn packaging(running: &RunningFile) -> Packaging {
    match running {
        RunningFile::AppImage(_) => Packaging::AppImage,
        RunningFile::Binary(_) => Packaging::Executable,
    }
}

/// Where the running `app` is installed, and whether it may replace itself; a `debug_build`
/// never does.
#[must_use]
pub fn install_location(app: &AppIdentity, debug_build: bool) -> InstallLocation {
    location::locate(
        app,
        debug_build,
        AppImageEnv::from_env(),
        |env, can_replace| resolve(app, env, can_replace),
    )
}

/// The `AppImage` or the release binary updates itself, in place, and only when
/// `can_replace(file)` says the user may rename and remove it.
fn resolve(
    app: &AppIdentity,
    env: &AppImageEnv,
    can_replace: &dyn Fn(&Path) -> bool,
) -> Result<PathBuf, String> {
    match env.running_file() {
        RunningFile::AppImage(file) => resolve_appimage(&file, can_replace),
        RunningFile::Binary(executable) => resolve_executable(app, &executable, can_replace),
    }
}

fn resolve_appimage(
    appimage: &Path,
    can_replace: &dyn Fn(&Path) -> bool,
) -> Result<PathBuf, String> {
    if !appimage.is_absolute() || !appimage.is_file() {
        return Err(format!(
            "the AppImage cannot be found at {}",
            appimage.display()
        ));
    }
    if !can_replace(appimage) {
        return Err("the folder of the AppImage is not writable for you".into());
    }
    Ok(appimage.to_path_buf())
}

/// The sentence to show when updates have to be installed by hand.
pub(crate) fn manual_only_text(app: &AppIdentity, reason: &str) -> String {
    format!(
        "{} installs updates itself only when it runs as the AppImage or the downloaded \
         program, but {reason}.",
        app.name
    )
}

/// Whether `/proc/<pid>/stat` exists and the process is no zombie (`Z`) or dead (`X`).
pub(crate) fn process_alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| !matches!(process_state(&stat), Some('Z' | 'X')))
}

/// The state field of `/proc/<pid>/stat`, which follows the parenthesised command name (that
/// may itself contain parentheses and spaces).
fn process_state(stat: &str) -> Option<char> {
    let (_, after_name) = stat.rsplit_once(')')?;
    after_name.trim_start().chars().next()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;
    use crate::identity::demo;
    use crate::native::single_file::fakes::fake_cargo_build;
    pub(crate) use crate::native::single_file::fakes::{fake_asset, fake_staged, verify_staged};
    use crate::staging::EXECUTABLE_MODE;
    use crate::swap::{new_update_path, partial_update_path};
    use crate::version::Version;

    /// The release asset the flow tests use.
    pub(crate) const ASSET: &str = "demo-linux-x86_64.AppImage";

    /// An executable `Demo.AppImage` in version 0.1.0 in `<dir>/Applications`; returns its
    /// path.
    pub(crate) fn fake_install(dir: &Path) -> PathBuf {
        let applications = dir.join("Applications");
        std::fs::create_dir_all(&applications).unwrap();
        let install = applications.join("Demo.AppImage");
        std::fs::write(&install, fake_asset(dir, "0.1.0")).unwrap();
        std::fs::set_permissions(&install, Permissions::from_mode(EXECUTABLE_MODE)).unwrap();
        install
    }

    #[test]
    fn the_running_file_decides_the_packaging() {
        let appimage = RunningFile::AppImage("/home/u/Demo.AppImage".into());
        assert_eq!(packaging(&appimage), Packaging::AppImage);
        let binary = RunningFile::Binary("/home/u/bin/demo".into());
        assert_eq!(packaging(&binary), Packaging::Executable);
    }

    fn env(appimage: Option<&Path>, appdir: Option<&str>) -> AppImageEnv {
        AppImageEnv {
            executable: "/tmp/.mount_demoAbC/usr/bin/demo".into(),
            appimage: appimage.map(Path::to_path_buf),
            appdir: appdir.map(PathBuf::from),
        }
    }

    /// The plain binary at `executable`, started without the `AppImage` runtime.
    fn binary_env(executable: &Path) -> AppImageEnv {
        AppImageEnv {
            executable: executable.to_path_buf(),
            appimage: None,
            appdir: None,
        }
    }

    #[test]
    fn an_appimage_in_a_writable_folder_updates_itself() {
        let dir = tempfile::tempdir().unwrap();
        let install = fake_install(dir.path());
        let env = env(Some(&install), Some("/tmp/.mount_demoAbC"));
        assert_eq!(resolve(&demo(), &env, &|_| true), Ok(install));
    }

    #[test]
    fn a_release_binary_in_a_writable_folder_updates_itself() {
        let dir = tempfile::tempdir().unwrap();
        let install = fake_install(dir.path()).with_file_name("demo");
        assert_eq!(
            resolve(&demo(), &binary_env(&install), &|_| true),
            Ok(install.clone())
        );
        let outside_the_mount = env(Some(&install), Some("/tmp/.mount_other"));
        assert_eq!(
            resolve(&demo(), &outside_the_mount, &|_| true),
            Ok("/tmp/.mount_demoAbC/usr/bin/demo".into())
        );
    }

    #[test]
    fn everything_else_only_notifies() {
        let dir = tempfile::tempdir().unwrap();
        let install = fake_install(dir.path());
        let mount = Some("/tmp/.mount_demoAbC");
        let missing = dir.path().join("Applications/Gone.AppImage");
        let relative = Path::new("Demo.AppImage");
        let built = binary_env(&fake_cargo_build(dir.path()));
        let binary = binary_env(&install.with_file_name("demo"));
        let cases = [
            (built, true, "build folder"),
            (binary, false, "folder of Demo is not writable"),
            (env(Some(&missing), mount), true, "cannot be found"),
            (env(Some(relative), mount), true, "cannot be found"),
            (
                env(Some(&install), mount),
                false,
                "AppImage is not writable",
            ),
        ];
        for (env, replaceable, expected) in cases {
            let reason = resolve(&demo(), &env, &|_| replaceable).unwrap_err();
            assert!(reason.contains(expected), "{:?}: {reason}", env.executable);
        }
    }

    #[test]
    fn stages_an_executable_copy_and_replaces_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let install = fake_install(dir.path());
        let downloaded = dir.path().join("download.AppImage");
        std::fs::write(&downloaded, fake_asset(dir.path(), "0.2.0")).unwrap();
        std::fs::set_permissions(&downloaded, Permissions::from_mode(0o600)).unwrap();
        std::fs::write(new_update_path(&install), "old leftover").unwrap();
        std::fs::write(partial_update_path(&install), "broken copy").unwrap();
        let version = Version::parse("0.2.0").unwrap();

        let staged = prepare_update(&demo(), &downloaded, version, &install).unwrap();
        assert_eq!(staged, new_update_path(&install));
        verify_staged(&staged, "0.2.0");
        assert!(!partial_update_path(&install).exists());
        assert!(!downloaded.exists());
        verify_staged(&install, "0.1.0");
    }

    #[test]
    fn the_manual_text_names_the_app() {
        let text = manual_only_text(&demo(), "this is a development build");
        assert!(text.starts_with("Demo installs updates itself"), "{text}");
    }

    #[test]
    fn reads_the_state_after_the_command_name() {
        assert_eq!(process_state("42 (demo) S 1 42"), Some('S'));
        assert_eq!(process_state("42 (a) b (c)) Z 1 42"), Some('Z'));
        assert_eq!(process_state("garbage"), None);
    }

    #[test]
    fn own_process_is_alive_and_a_missing_one_is_not() {
        assert!(process_alive(std::process::id()));
        assert!(!process_alive(u32::MAX));
    }
}
