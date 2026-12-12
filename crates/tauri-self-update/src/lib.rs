//! Self-update from GitHub Releases for Rust and Tauri apps on macOS, Linux and Windows.
//!
//! A check fetches the latest release of the app's [`GitHubRepo`], picks the asset for this
//! machine ([`AssetNaming`]: a zip of the app bundle on macOS, an `AppImage` or the plain
//! program on Linux, an executable on Windows), verifies it against the release's `SHA256SUMS`
//! under `<app data>/updates/<tag>/`, checks it and moves it next to the installation
//! (`<install>.new-update`). The running installation is never written: applying the update
//! quits the app, and a helper (the installed app started with `--<slug>-apply-update`, see
//! [`helper::run_if_requested`]) waits for the exit, swaps the installations (on Linux in one
//! atomic rename, on macOS and Windows with a rollback on failure) and, on macOS, opens the app
//! again. What differs per platform lives in `native`.
//!
//! Releases are unsigned; the checksum file guards against broken or swapped downloads, not
//! against a compromised release.
//!
//! An app describes itself with an [`AppIdentity`], builds an [`UpdaterConfig`], creates the
//! [`Updater`] with a [`ReleaseSource`] ([`GitHubSource`], or a [`DirectorySource`] for trying
//! updates by hand) and forwards the user's [`UpdateCommand`]s to [`Updater::handle`].

mod assets;
#[cfg(test)]
mod compatibility;
mod fs;
pub mod helper;
mod identity;
mod location;
mod native;
mod release;
mod service;
mod source;
mod staging;
mod store;
mod swap;
mod version;

pub use assets::{AssetNaming, Os, Packaging, Target};
pub use identity::AppIdentity;
pub use location::InstallLocation;
pub use native::install_location;
pub use release::GitHubRepo;
pub use service::{LogSink, StatusSink, Updater, UpdaterAction, UpdaterConfig};
pub use source::{DirectorySource, Download, GitHubSource, ReleaseSource};
pub use tauri_self_update_protocol::{UpdateCommand, UpdateState, UpdateStatus};
pub use version::Version;
