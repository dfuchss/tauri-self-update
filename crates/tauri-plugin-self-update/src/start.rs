//! Creates and starts the updater when the plugin is set up.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_self_update::{
    DirectorySource, GitHubSource, LogSink, ReleaseSource, StatusSink, Updater, UpdaterConfig,
    Version,
};
use tauri_self_update_protocol::EVENT_STATUS;

use crate::Builder;
use crate::state::PluginState;

/// Whether this build honours [`Builder::dev_release_dir`]: a debug build, or a release build
/// with the feature `dev-release-dir` (to test a release bundle). Releases are not signed and the
/// folder brings its own checksums, so a shipped build must not install from it.
const DEV_RELEASE_DIR_ALLOWED: bool = cfg!(debug_assertions) || cfg!(feature = "dev-release-dir");

/// Starts the updater configured by `builder` and registers it as state of `app`.
pub(crate) fn start<R: Runtime>(mut builder: Builder<R>, app: &AppHandle<R>) -> io::Result<()> {
    builder.dev_release_dir = honoured_dev_release_dir(
        builder.dev_release_dir.take(),
        DEV_RELEASE_DIR_ALLOWED,
        &builder.log,
    );
    let version = app.package_info().version.to_string();
    let config = config(&builder, app, &version)?;
    (builder.log)(&format!("updater: installation {:?}", config.location));
    let source = source(&builder, &version);
    let updater = Updater::new(
        config,
        source,
        Arc::clone(&builder.log),
        status_sink(app, builder.emit_to),
    );
    updater.start()?;
    app.manage(PluginState {
        updater,
        quit: builder.quit,
    });
    Ok(())
}

fn config<R: Runtime>(
    builder: &Builder<R>,
    app: &AppHandle<R>,
    version: &str,
) -> io::Result<UpdaterConfig> {
    let data_dir = match &builder.data_dir {
        Some(dir) => dir.clone(),
        None => app.path().app_data_dir().map_err(io::Error::other)?,
    };
    // A debug build updates itself only from a local release folder, and without one it asks
    // GitHub only when the user checks by hand.
    let debug_build = cfg!(debug_assertions) && builder.dev_release_dir.is_none();
    Ok(UpdaterConfig {
        app: builder.app.clone(),
        repo: builder.repo.clone(),
        assets: builder.assets,
        current_version: Version::parse(version),
        location: tauri_self_update::install_location(&builder.app, debug_build),
        data_dir,
        automatic_checks: !debug_build,
        manual_checks_only: builder.manual_checks_only,
    })
}

/// The release folder the updater uses: `dir` if this build may use one (`allowed`), else
/// `None` (GitHub), with a warning that the folder is ignored.
fn honoured_dev_release_dir(dir: Option<PathBuf>, allowed: bool, log: &LogSink) -> Option<PathBuf> {
    match dir {
        Some(dir) if !allowed => {
            log(&format!(
                "updater: warning: ignoring the release folder {}: a release build uses it only \
                 with the feature `dev-release-dir`; releases from GitHub",
                dir.display()
            ));
            None
        }
        dir => dir,
    }
}

fn source<R: Runtime>(builder: &Builder<R>, version: &str) -> Box<dyn ReleaseSource> {
    match &builder.dev_release_dir {
        Some(dir) => {
            (builder.log)(&format!("updater: releases from {}", dir.display()));
            Box::new(DirectorySource::new(dir.clone()))
        }
        None => Box::new(GitHubSource::new(&builder.app, version)),
    }
}

/// Sends every status to the window `emit_to`, or to all windows.
fn status_sink<R: Runtime>(app: &AppHandle<R>, emit_to: Option<String>) -> StatusSink {
    let app = app.clone();
    Arc::new(move |status| {
        // A closed window has no one left to tell.
        let _ = match &emit_to {
            Some(label) => app.emit_to(label.as_str(), EVENT_STATUS, status),
            None => app.emit(EVENT_STATUS, status),
        };
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A log that keeps its lines.
    fn recording_log() -> (LogSink, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&lines);
        let log: LogSink = Arc::new(move |line: &str| sink.lock().unwrap().push(line.to_owned()));
        (log, lines)
    }

    #[test]
    fn an_allowed_build_uses_the_folder_silently() {
        let (log, lines) = recording_log();
        let dir = PathBuf::from("/releases");
        assert_eq!(
            honoured_dev_release_dir(Some(dir.clone()), true, &log),
            Some(dir)
        );
        assert!(lines.lock().unwrap().is_empty());
    }

    #[test]
    fn a_release_build_ignores_the_folder_with_a_warning() {
        let (log, lines) = recording_log();
        assert_eq!(
            honoured_dev_release_dir(Some(PathBuf::from("/releases")), false, &log),
            None
        );
        let lines = lines.lock().unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("warning"));
        assert!(lines[0].contains("/releases"));
    }

    #[test]
    fn without_a_folder_nothing_is_logged() {
        for allowed in [true, false] {
            let (log, lines) = recording_log();
            assert_eq!(honoured_dev_release_dir(None, allowed, &log), None);
            assert!(lines.lock().unwrap().is_empty());
        }
    }
}
