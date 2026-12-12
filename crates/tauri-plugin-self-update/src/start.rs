//! Creates and starts the updater when the plugin is set up.

use std::io;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_self_update::{
    DirectorySource, GitHubSource, ReleaseSource, StatusSink, Updater, UpdaterConfig, Version,
};
use tauri_self_update_protocol::EVENT_STATUS;

use crate::Builder;
use crate::state::PluginState;

/// Starts the updater configured by `builder` and registers it as state of `app`.
pub(crate) fn start<R: Runtime>(builder: Builder<R>, app: &AppHandle<R>) -> io::Result<()> {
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
    })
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
