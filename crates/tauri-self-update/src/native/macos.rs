//! macOS: the release is a zip of the app bundle, only bundles in an Applications folder update
//! themselves, and the helper opens the swapped bundle again.

mod archive;
mod bundle;
mod quarantine;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::assets::{Os, Packaging};
use crate::identity::AppIdentity;
use crate::location::{self, InstallLocation};
use crate::staging::place_next_to_install;
use crate::version::Version;

/// The operating system.
pub(crate) const OS: Os = Os::MacOs;
/// The helper opens the swapped bundle again.
pub(crate) const RELAUNCHES_AFTER_SWAP: bool = true;
/// The bundle is a folder, which a rename cannot replace: it is moved aside first.
pub(crate) const SWAPS_IN_ONE_RENAME: bool = false;

/// The app is always a bundle.
pub(crate) fn current_packaging() -> Packaging {
    Packaging::AppBundle
}

/// Where the running `app` is installed, and whether it may replace itself; a `debug_build`
/// never does.
#[must_use]
pub fn install_location(app: &AppIdentity, debug_build: bool) -> InstallLocation {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    location::locate(
        app,
        debug_build,
        std::env::current_exe(),
        |executable, can_replace| resolve(app, executable, home.as_deref(), can_replace),
    )
}

/// Decides for the running `executable` (`<bundle>/Contents/MacOS/<name>`). Only bundles
/// directly in `/Applications` or `~/Applications` update themselves, and only when
/// `can_replace(bundle)` says the user may rename and remove it and the app names the bundle
/// identifier an update must have.
fn resolve(
    app: &AppIdentity,
    executable: &Path,
    home: Option<&Path>,
    can_replace: &dyn Fn(&Path) -> bool,
) -> Result<PathBuf, String> {
    let name = &app.name;
    if app.bundle_identifier.is_none() {
        return Err(format!(
            "{name} names no bundle identifier to check updates with"
        ));
    }
    let Some(bundle) = bundle_of(executable) else {
        return Err(format!("{name} is not running from an app bundle"));
    };
    if bundle.to_string_lossy().contains("/AppTranslocation/") {
        return Err(format!(
            "macOS runs {name} from a temporary location; move it to Applications"
        ));
    }
    let in_applications = bundle.parent().is_some_and(|parent| {
        parent == Path::new("/Applications")
            || home.is_some_and(|home| parent == home.join("Applications"))
    });
    if !in_applications {
        return Err(format!(
            "{name} is not installed in the Applications folder"
        ));
    }
    if !can_replace(&bundle) {
        let bundle_name = bundle.file_name().unwrap_or_default().to_string_lossy();
        return Err(format!(
            "the Applications folder or {bundle_name} is not writable for you"
        ));
    }
    Ok(bundle)
}

/// `<bundle>.app` of `<bundle>.app/Contents/MacOS/<executable>`.
fn bundle_of(executable: &Path) -> Option<PathBuf> {
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_bundle = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app";
    is_bundle.then(|| bundle.to_path_buf())
}

/// Why a release without the file for this machine is only announced.
pub(crate) const NO_DOWNLOAD_REASON: &str = "the release has no download for this Mac";

/// The sentence to show when updates have to be installed by hand.
pub(crate) fn manual_only_text(app: &AppIdentity, reason: &str) -> String {
    format!(
        "{} installs updates itself only from the Applications folder, but {reason}.",
        app.name
    )
}

/// Extracts the verified zip `downloaded` next to it, checks that the bundle is `app` in
/// `version` and moves it next to the install (`<install>.new-update`), which it returns.
pub(crate) fn prepare_update(
    app: &AppIdentity,
    downloaded: &Path,
    version: Version,
    install: &Path,
) -> Result<PathBuf, String> {
    let identifier = app
        .bundle_identifier
        .as_deref()
        .ok_or_else(|| format!("{} names no bundle identifier", app.name))?;
    let extracted = downloaded.with_file_name("extracted");
    archive::extract(downloaded, &extracted)?;
    let bundle = bundle::find_bundle(&extracted)?;
    bundle::verify(&bundle, identifier, version)?;
    quarantine::remove_quarantine(&bundle)?;
    let staged = place_next_to_install(&bundle, install, copy_bundle)?;
    let _ = std::fs::remove_dir_all(&extracted);
    Ok(staged)
}

/// Copies the bundle with `ditto` (which may set the quarantine again, so it is cleared).
fn copy_bundle(bundle: &Path, to: &Path) -> std::io::Result<()> {
    let status = Command::new("/usr/bin/ditto")
        .arg(bundle)
        .arg(to)
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other(format!("ditto failed: {status}")));
    }
    quarantine::remove_quarantine(to).map_err(std::io::Error::other)
}

/// The helper is the app's own (installed, already trusted) executable.
pub(crate) fn helper_executable(_install: &Path) -> std::io::Result<PathBuf> {
    std::env::current_exe()
}

/// `ps -p` exits with 0 while the process exists.
pub(crate) fn process_alive(pid: u32) -> bool {
    Command::new("/bin/ps")
        .args(["-p", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Processes other than this one running from `<install>` (a second instance started from
/// the same bundle).
pub(crate) fn processes_running_from(install: &Path) -> Result<Vec<u32>, String> {
    processes_running_below(&install.join("Contents/MacOS"))
}

/// Processes other than this one whose executable lies in `macos_dir`, from `ps`.
fn processes_running_below(macos_dir: &Path) -> Result<Vec<u32>, String> {
    let output = Command::new("/bin/ps")
        .args(["-axo", "pid=,comm="])
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run ps: {error}"))?;
    if !output.status.success() {
        return Err(format!("ps failed: {}", output.status));
    }
    Ok(pids_running_from(
        &String::from_utf8_lossy(&output.stdout),
        macos_dir,
        std::process::id(),
    ))
}

/// The ids in `ps -o pid=,comm=` output (`comm` is the executable's full path on macOS) of
/// processes other than `own_pid` running an executable below `macos_dir`.
fn pids_running_from(ps_output: &str, macos_dir: &Path, own_pid: u32) -> Vec<u32> {
    ps_output
        .lines()
        .filter_map(|line| {
            let (pid, executable) = line.trim_start().split_once(' ')?;
            let pid: u32 = pid.parse().ok()?;
            let inside = Path::new(executable.trim_start()).starts_with(macos_dir);
            (inside && pid != own_pid).then_some(pid)
        })
        .collect()
}

/// Opens the installation (`open` only activates an instance that still runs).
pub(crate) fn relaunch(install: &Path) {
    let _ = Command::new("/usr/bin/open").arg(install).status();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::identity::demo;
    use crate::native::macos::bundle::tests::fake_bundle;
    use crate::swap::new_update_path;

    /// The release asset the flow tests use.
    pub(crate) const ASSET: &str = "demo-macos-arm64.zip";
    /// The bundle identifier of [`demo`].
    pub(crate) const BUNDLE_IDENTIFIER: &str = "org.example.demo";

    /// A `Demo.app` in version 0.1.0 in `<dir>/Applications`; returns its path.
    pub(crate) fn fake_install(dir: &Path) -> PathBuf {
        let applications = dir.join("Applications");
        std::fs::create_dir_all(&applications).unwrap();
        fake_bundle(&applications, BUNDLE_IDENTIFIER, "0.1.0")
    }

    /// The release asset of the app in `version`, built in a folder below `dir`.
    pub(crate) fn fake_asset(dir: &Path, version: &str) -> Vec<u8> {
        fake_zip(dir, BUNDLE_IDENTIFIER, version)
    }

    /// The zip of a `Demo.app` with the given identifier and version.
    pub(crate) fn fake_zip(dir: &Path, identifier: &str, version: &str) -> Vec<u8> {
        let build = dir.join(format!("build-{version}"));
        let bundle = fake_bundle(&build, identifier, version);
        let zip = build.join(ASSET);
        let status = Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&bundle)
            .arg(&zip)
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::read(zip).unwrap()
    }

    /// Stages a `Demo.app` in `version`, built in a folder below `dir`, next to `install`.
    pub(crate) fn fake_staged(dir: &Path, install: &Path, version: &str) {
        let build = dir.join(format!("staged-{version}"));
        let bundle = fake_bundle(&build, BUNDLE_IDENTIFIER, version);
        std::fs::rename(bundle, new_update_path(install)).unwrap();
    }

    /// Fails unless `path` is a complete app in `version`.
    pub(crate) fn verify_staged(path: &Path, version: &str) {
        bundle::verify(path, BUNDLE_IDENTIFIER, Version::parse(version).unwrap()).unwrap();
    }

    fn resolve_as(
        app: &AppIdentity,
        executable: &str,
        replaceable: bool,
    ) -> Result<PathBuf, String> {
        resolve(
            app,
            Path::new(executable),
            Some(Path::new("/Users/test")),
            &|_| replaceable,
        )
    }

    fn resolve_for(executable: &str, replaceable: bool) -> Result<PathBuf, String> {
        resolve_as(&demo(), executable, replaceable)
    }

    #[test]
    fn bundles_in_applications_update_themselves() {
        for (executable, bundle) in [
            (
                "/Applications/Demo.app/Contents/MacOS/demo",
                "/Applications/Demo.app",
            ),
            (
                "/Users/test/Applications/Demo.app/Contents/MacOS/Demo",
                "/Users/test/Applications/Demo.app",
            ),
        ] {
            assert_eq!(resolve_for(executable, true), Ok(bundle.into()));
        }
    }

    #[test]
    fn everything_else_only_notifies() {
        let cases = [
            (
                "/Users/test/src/demo/target/release/demo",
                true,
                "Demo is not running from an app bundle",
            ),
            (
                "/private/var/folders/x/AppTranslocation/1/d/Demo.app/Contents/MacOS/demo",
                true,
                "temporary",
            ),
            (
                "/Users/test/Downloads/Demo.app/Contents/MacOS/demo",
                true,
                "Applications",
            ),
            (
                "/Volumes/Demo/Demo.app/Contents/MacOS/demo",
                true,
                "Applications",
            ),
            (
                "/Applications/Tools/Demo.app/Contents/MacOS/demo",
                true,
                "Applications",
            ),
            (
                "/Applications/Demo.app/Contents/MacOS/demo",
                false,
                "Demo.app is not writable",
            ),
        ];
        for (executable, replaceable, expected) in cases {
            let reason = resolve_for(executable, replaceable).unwrap_err();
            assert!(reason.contains(expected), "{executable}: {reason}");
        }
    }

    #[test]
    fn an_app_without_a_bundle_identifier_only_notifies() {
        let app = AppIdentity::new("Demo", "demo");
        let reason =
            resolve_as(&app, "/Applications/Demo.app/Contents/MacOS/demo", true).unwrap_err();
        assert!(reason.contains("bundle identifier"), "{reason}");
        let dir = tempfile::tempdir().unwrap();
        let error = prepare_update(
            &app,
            &dir.path().join("demo.zip"),
            Version::parse("0.2.0").unwrap(),
            &fake_install(dir.path()),
        )
        .unwrap_err();
        assert!(error.contains("bundle identifier"), "{error}");
    }

    #[test]
    fn the_manual_text_names_the_app() {
        let text = manual_only_text(&demo(), "this is a development build");
        assert!(text.starts_with("Demo installs updates itself"), "{text}");
    }

    #[test]
    fn finds_other_processes_running_from_the_bundle() {
        let ps_output = "\
    1 /sbin/launchd
  815 /Applications/Demo.app/Contents/MacOS/demo
  900 /Applications/Demo.app/Contents/MacOS/demo
  901 /Applications/Demo.app.new-update/Contents/MacOS/demo
  902 /Applications/Demo Beta.app/Contents/MacOS/demo
garbage
";
        let macos_dir = Path::new("/Applications/Demo.app/Contents/MacOS");
        assert_eq!(pids_running_from(ps_output, macos_dir, 900), vec![815]);
        let beta = Path::new("/Applications/Demo Beta.app/Contents/MacOS");
        assert_eq!(pids_running_from(ps_output, beta, 900), vec![902]);
    }

    #[test]
    fn the_own_process_is_not_counted() {
        let executable = std::env::current_exe().unwrap();
        let running = processes_running_below(executable.parent().unwrap()).unwrap();
        assert!(!running.contains(&std::process::id()), "{running:?}");
    }
}
