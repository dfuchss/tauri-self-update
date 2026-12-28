//! The updater's state machine: checks on startup and periodically, stages a newer release
//! and hands over to the swap helper when the user applies it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri_self_update_protocol::{UpdateCommand, UpdateState, UpdateStatus};

use crate::assets::{AssetNaming, Target};
use crate::fs::{lock_ignoring_poison, now_ms};
use crate::helper::HelperPlan;
use crate::identity::AppIdentity;
use crate::location::InstallLocation;
use crate::native;
use crate::release::{GitHubRepo, Release};
use crate::source::ReleaseSource;
use crate::staging::{StageRequest, remove_if_present, stage};
use crate::store::{SwapResult, UpdaterFiles, UpdaterSettings};
use crate::swap::{new_update_path, old_update_path, partial_update_path};
use crate::version::Version;

/// Time between automatic checks.
const CHECK_INTERVAL_MS: u64 = 6 * 60 * 60 * 1000;
/// The first check waits until the app's startup work is done.
const STARTUP_DELAY: Duration = Duration::from_secs(30);
/// How often the background thread looks whether a check is due.
const TICK: Duration = Duration::from_mins(15);

/// Receives the updater's log lines (each starts with `updater:`).
pub type LogSink = Arc<dyn Fn(&str) + Send + Sync>;
/// Receives every new [`UpdateStatus`], for example to send it to the UI.
pub type StatusSink = Arc<dyn Fn(&UpdateStatus) + Send + Sync>;

/// What the running app is.
#[derive(Debug, Clone)]
pub struct UpdaterConfig {
    /// Who the app is.
    pub app: AppIdentity,
    /// Where its releases are published.
    pub repo: GitHubRepo,
    /// How its release assets are named.
    pub assets: AssetNaming,
    /// `None` turns the updater off (a version that is no plain release version).
    pub current_version: Option<Version>,
    /// The running installation, usually from [`crate::install_location`].
    pub location: InstallLocation,
    /// `<app data>`: `updater.json` and `updates/` live there.
    pub data_dir: PathBuf,
    /// Check on startup and periodically. `false` (e.g. a development build) leaves checking to
    /// an explicit [`UpdateCommand::CheckNow`].
    pub automatic_checks: bool,
    /// The app offers no automatic checks at all: nothing reaches the network before an
    /// explicit [`UpdateCommand::CheckNow`], whatever `automatic_checks` and the stored setting
    /// say, [`UpdateCommand::SetAutoCheck`] has no effect and the status tells the UI to offer
    /// no switch ([`UpdateStatus::manual_checks_only`]).
    pub manual_checks_only: bool,
}

/// What the app has to do after an [`UpdateCommand`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdaterAction {
    /// Nothing.
    None,
    /// Quit gracefully; the helper starts when the app exits ([`Updater::launch_pending_helper`]).
    Quit,
    /// Open this URL in the browser.
    OpenUrl(String),
}

/// What a check does with the latest release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CheckDecision {
    UpToDate,
    /// Newer, but this installation cannot install it itself; `reason` says why.
    ManualOnly {
        reason: String,
    },
    AlreadyStaged,
    Stage {
        install: PathBuf,
        asset_name: String,
    },
}

/// Never a downgrade: only strictly newer releases are offered. `asset_name` is the release
/// file for this machine.
pub(crate) fn decide(
    current: Version,
    release: Option<&Release>,
    location: &InstallLocation,
    asset_name: Option<&str>,
    staged: Option<Version>,
) -> CheckDecision {
    let Some(release) = release.filter(|release| release.version > current) else {
        return CheckDecision::UpToDate;
    };
    let bundle = match location {
        InstallLocation::ManualOnly { reason } => {
            return CheckDecision::ManualOnly {
                reason: reason.clone(),
            };
        }
        InstallLocation::SelfUpdatable { bundle } => bundle,
    };
    let Some(asset_name) = asset_name.filter(|name| release.assets.contains_key(*name)) else {
        return CheckDecision::ManualOnly {
            reason: native::NO_DOWNLOAD_REASON.into(),
        };
    };
    if staged == Some(release.version) {
        return CheckDecision::AlreadyStaged;
    }
    CheckDecision::Stage {
        install: bundle.clone(),
        asset_name: asset_name.to_string(),
    }
}

/// A staged update stays offered whatever a check reports.
fn ready_or(staged: Option<Version>, fallback: UpdateState) -> UpdateState {
    match staged {
        Some(version) => UpdateState::Ready {
            version: version.to_string(),
        },
        None => fallback,
    }
}

struct Shared {
    config: UpdaterConfig,
    /// The release asset for this machine, named once at the start.
    asset_name: Option<String>,
    source: Box<dyn ReleaseSource>,
    files: UpdaterFiles,
    log: LogSink,
    on_status: StatusSink,
    status: Mutex<UpdateStatus>,
    settings: Mutex<UpdaterSettings>,
    staged: Mutex<Option<Version>>,
    page_url: Mutex<String>,
    pending: Mutex<Option<HelperPlan>>,
    /// Held during a check (network I/O), so checks never overlap.
    checking: Mutex<()>,
}

/// The updater of one app. Cheap to clone; all clones drive the same updater.
#[derive(Clone)]
pub struct Updater {
    shared: Arc<Shared>,
}

impl Updater {
    /// An updater that fetches releases from `source`, logs to `log` and reports every new
    /// status to `on_status`. It does nothing until [`Updater::start`] or a command.
    #[must_use]
    pub fn new(
        config: UpdaterConfig,
        source: Box<dyn ReleaseSource>,
        log: LogSink,
        on_status: StatusSink,
    ) -> Updater {
        let files = UpdaterFiles::new(config.data_dir.clone());
        let settings = files.load_settings();
        let status = UpdateStatus {
            state: UpdateState::Idle,
            auto_check: settings.auto_check && !config.manual_checks_only,
            manual_reason: config
                .location
                .manual_reason()
                .map(|reason| native::manual_only_text(&config.app, reason)),
            relaunches: native::RELAUNCHES_AFTER_SWAP,
            last_failure: None,
            manual_checks_only: config.manual_checks_only,
        };
        let asset_name = config.assets.asset_name(&config.app, &Target::current());
        let page_url = config.repo.latest_release_page();
        let shared = Shared {
            config,
            asset_name,
            source,
            files,
            log,
            on_status,
            status: Mutex::new(status),
            settings: Mutex::new(settings),
            staged: Mutex::new(None),
            page_url: Mutex::new(page_url),
            pending: Mutex::new(None),
            checking: Mutex::new(()),
        };
        Updater {
            shared: Arc::new(shared),
        }
    }

    /// The current status.
    #[must_use]
    pub fn status(&self) -> UpdateStatus {
        lock_ignoring_poison(&self.shared.status).clone()
    }

    /// Cleans up after the previous run, then checks after a short delay and every few hours
    /// while automatic checks are on, on a thread of its own. With
    /// [`UpdaterConfig::manual_checks_only`] it only cleans up.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub fn start(&self) -> std::io::Result<()> {
        let updater = self.clone();
        std::thread::Builder::new()
            .name("updater".into())
            .spawn(move || {
                updater.clean_up_after_previous_run();
                if updater.shared.config.current_version.is_none() {
                    updater.log("updater off: the app version is no release version");
                    return;
                }
                if updater.shared.config.manual_checks_only {
                    updater.log("manual checks only");
                    return;
                }
                if !updater.shared.config.automatic_checks {
                    updater.log("updater: no automatic checks in this build");
                    return;
                }
                std::thread::sleep(STARTUP_DELAY);
                loop {
                    updater.check_if_due(now_ms());
                    std::thread::sleep(TICK);
                }
            })
            .map(|_| ())
    }

    /// Carries out `command` (a check runs on a thread of its own) and says what the app has to
    /// do next.
    #[must_use = "the app has to carry out the action"]
    pub fn handle(&self, command: &UpdateCommand) -> UpdaterAction {
        match command {
            UpdateCommand::CheckNow => {
                let updater = self.clone();
                let spawned = std::thread::Builder::new()
                    .name("update-check".into())
                    .spawn(move || updater.check());
                if let Err(error) = spawned {
                    self.log(&format!("cannot start the update check: {error}"));
                }
                UpdaterAction::None
            }
            UpdateCommand::SetAutoCheck { .. } if self.shared.config.manual_checks_only => {
                UpdaterAction::None
            }
            UpdateCommand::SetAutoCheck { enabled } => {
                let enabled = *enabled;
                self.change_settings(|settings| settings.auto_check = enabled);
                self.set_status(|status| status.auto_check = enabled);
                UpdaterAction::None
            }
            UpdateCommand::ApplyUpdate => self.prepare_apply_update(),
            UpdateCommand::OpenReleasePage => {
                UpdaterAction::OpenUrl(lock_ignoring_poison(&self.shared.page_url).clone())
            }
        }
    }

    /// Starts the prepared helper; call when the app exits. Returns whether it started. A
    /// helper that cannot start is reported on the next start.
    #[must_use = "the app may log whether the helper started"]
    pub fn launch_pending_helper(&self) -> bool {
        let Some(plan) = lock_ignoring_poison(&self.shared.pending).take() else {
            return false;
        };
        match native::helper_executable(&plan.install)
            .and_then(|executable| plan.spawn(&self.shared.config.app, &executable))
        {
            Ok(()) => {
                self.log(&format!("update helper started for {}", plan.version));
                true
            }
            Err(error) => {
                self.log(&format!("cannot start the update helper: {error}"));
                let result = SwapResult {
                    success: false,
                    version: plan.version,
                    message: format!("the update helper did not start: {error}"),
                };
                let _ = UpdaterFiles::write_swap_result(&plan.updates_dir, &result);
                false
            }
        }
    }

    fn log(&self, message: &str) {
        (self.shared.log)(&format!("updater: {message}"));
    }

    fn set_status(&self, change: impl FnOnce(&mut UpdateStatus)) {
        let status = {
            let mut status = lock_ignoring_poison(&self.shared.status);
            change(&mut status);
            status.clone()
        };
        (self.shared.on_status)(&status);
    }

    fn set_state(&self, state: UpdateState) {
        self.set_status(|status| status.state = state);
    }

    fn staged(&self) -> Option<Version> {
        *lock_ignoring_poison(&self.shared.staged)
    }

    fn set_staged(&self, version: Option<Version>) {
        *lock_ignoring_poison(&self.shared.staged) = version;
        self.change_settings(|settings| {
            settings.staged_version = version.map(|version| version.to_string());
        });
    }

    fn change_settings(&self, change: impl FnOnce(&mut UpdaterSettings)) {
        let mut settings = lock_ignoring_poison(&self.shared.settings);
        change(&mut settings);
        if let Err(error) = self.shared.files.save_settings(&settings) {
            self.log(&format!("cannot save the updater settings: {error}"));
        }
    }

    /// The only way to a check nobody asked for.
    fn check_if_due(&self, now: u64) {
        if self.shared.config.manual_checks_only {
            return;
        }
        let settings = lock_ignoring_poison(&self.shared.settings).clone();
        if settings.auto_check && now.saturating_sub(settings.last_check_ms) >= CHECK_INTERVAL_MS {
            self.check();
        }
    }
}

mod checking;

#[cfg(test)]
mod tests;
