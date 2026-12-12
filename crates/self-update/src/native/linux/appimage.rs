//! How the app runs on Linux, from the `AppImage` or as the plain program file: the updater
//! replaces that file with the release asset of the same kind.

use std::io;
use std::path::PathBuf;

/// The file the user started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunningFile {
    /// The `AppImage` file (`$APPIMAGE`).
    AppImage(PathBuf),
    /// The program file itself (the release binary or a build from source).
    Binary(PathBuf),
}

/// What the `AppImage` runtime tells the running app about itself.
pub(crate) struct AppImageEnv {
    /// The running executable, inside the mounted (or extracted) `AppImage`.
    pub(crate) executable: PathBuf,
    /// `$APPIMAGE`: the `AppImage` file that was started.
    pub(crate) appimage: Option<PathBuf>,
    /// `$APPDIR` without symlinks (like `executable`): where the runtime mounted or extracted
    /// it.
    pub(crate) appdir: Option<PathBuf>,
}

impl AppImageEnv {
    pub(crate) fn from_env() -> io::Result<AppImageEnv> {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Ok(AppImageEnv {
            executable: std::env::current_exe()?,
            appimage: var("APPIMAGE"),
            appdir: var("APPDIR").and_then(|dir| std::fs::canonicalize(dir).ok()),
        })
    }

    /// The `AppImage` this process runs from, else the running executable. The executable has
    /// to lie below `$APPDIR`, so an `APPIMAGE` variable inherited by another program does not
    /// count.
    pub(crate) fn running_file(&self) -> RunningFile {
        match (&self.appimage, &self.appdir) {
            (Some(file), Some(dir)) if self.executable.starts_with(dir) => {
                RunningFile::AppImage(file.clone())
            }
            _ => RunningFile::Binary(self.executable.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(appimage: Option<&str>, appdir: Option<&str>) -> AppImageEnv {
        AppImageEnv {
            executable: "/tmp/.mount_demoAbC/usr/bin/demo".into(),
            appimage: appimage.map(PathBuf::from),
            appdir: appdir.map(PathBuf::from),
        }
    }

    #[test]
    fn only_an_executable_in_the_mount_runs_as_the_appimage() {
        let mount = Some("/tmp/.mount_demoAbC");
        let appimage = Some("/home/u/Demo.AppImage");
        assert_eq!(
            env(appimage, mount).running_file(),
            RunningFile::AppImage("/home/u/Demo.AppImage".into())
        );
        let binary = RunningFile::Binary("/tmp/.mount_demoAbC/usr/bin/demo".into());
        for other in [
            env(None, mount),
            env(appimage, None),
            env(appimage, Some("/tmp/.mount_other")),
        ] {
            assert_eq!(other.running_file(), binary);
        }
    }
}
