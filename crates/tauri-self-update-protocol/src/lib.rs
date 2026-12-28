//! The self-updater's contract with the app's UI. Only serde types and names, so it compiles to
//! native targets and to wasm32 alike.
//!
//! With the Tauri plugin `self-update` (see [`PLUGIN_NAME`]):
//!
//! - UI -> backend: command [`INVOKE_COMMAND`] with argument `{ command: UpdateCommand }`.
//! - UI initial load: command [`INVOKE_GET_STATUS`] returns an `Option<UpdateStatus>` (`None`:
//!   this build has no updater).
//! - backend -> UI: event [`EVENT_STATUS`] (payload [`UpdateStatus`]) after every change.

use serde::{Deserialize, Serialize};

/// Name of the Tauri plugin; its commands are invoked as `plugin:<name>|<command>`.
pub const PLUGIN_NAME: &str = "self-update";
/// Plugin command that returns the current [`UpdateStatus`].
pub const CMD_GET_STATUS: &str = "get_status";
/// Plugin command that takes an [`UpdateCommand`].
pub const CMD_COMMAND: &str = "command";
/// [`CMD_GET_STATUS`] as the UI invokes it.
pub const INVOKE_GET_STATUS: &str = "plugin:self-update|get_status";
/// [`CMD_COMMAND`] as the UI invokes it.
pub const INVOKE_COMMAND: &str = "plugin:self-update|command";
/// Event that carries every new [`UpdateStatus`].
pub const EVENT_STATUS: &str = "self-update://status";

/// What the user asks the updater to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UpdateCommand {
    /// Ask GitHub for the latest release now.
    CheckNow,
    /// Turn the automatic check on startup and every few hours on or off. No effect with
    /// [`UpdateStatus::manual_checks_only`].
    SetAutoCheck {
        /// Whether automatic checks run.
        enabled: bool,
    },
    /// Quit and swap in the staged update (only while [`UpdateState::Ready`]); macOS starts
    /// the app again, Linux and Windows leave that to the user ([`UpdateStatus::relaunches`]).
    ApplyUpdate,
    /// Open the release page of the offered update (or the latest release) in the browser.
    OpenReleasePage,
}

/// Where the updater is in its cycle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UpdateState {
    /// No check ran yet in this session.
    #[default]
    Idle,
    /// A check is running.
    Checking,
    /// The latest release is not newer than the running app.
    UpToDate,
    /// A newer release exists, but this installation cannot update itself (see
    /// [`UpdateStatus::manual_reason`]).
    Available {
        /// The version of the release.
        version: String,
    },
    /// The update is being downloaded.
    Downloading {
        /// The version of the release.
        version: String,
        /// `None` while the size is unknown.
        percent: Option<u8>,
    },
    /// Verified and staged next to the installation; quitting with
    /// [`UpdateCommand::ApplyUpdate`] installs it.
    Ready {
        /// The version of the staged release.
        version: String,
    },
    /// The last check or download failed.
    Failed {
        /// What went wrong, for the user.
        message: String,
    },
}

/// Everything the UI shows about updates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStatus {
    /// Where the updater is.
    pub state: UpdateState,
    /// Check on startup and periodically.
    pub auto_check: bool,
    /// Why updates have to be installed by hand (development build, not in Applications...),
    /// as a whole sentence; `None` when the app can update itself.
    pub manual_reason: Option<String>,
    /// The app starts again by itself after [`UpdateCommand::ApplyUpdate`] swapped the update
    /// in.
    pub relaunches: bool,
    /// The previous [`UpdateCommand::ApplyUpdate`] did not install the update, with the reason.
    pub last_failure: Option<String>,
    /// The app offers no automatic checks: only [`UpdateCommand::CheckNow`] checks, and a UI
    /// shows no switch for them.
    #[serde(default)]
    pub manual_checks_only: bool,
}

impl UpdateStatus {
    /// Whether an update is waiting for the user (an app may show it as a badge).
    #[must_use]
    pub fn has_update(&self) -> bool {
        matches!(
            self.state,
            UpdateState::Available { .. } | UpdateState::Ready { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invoke_names_are_the_plugin_commands() {
        assert_eq!(
            INVOKE_GET_STATUS,
            format!("plugin:{PLUGIN_NAME}|{CMD_GET_STATUS}")
        );
        assert_eq!(
            INVOKE_COMMAND,
            format!("plugin:{PLUGIN_NAME}|{CMD_COMMAND}")
        );
        assert!(EVENT_STATUS.starts_with(PLUGIN_NAME));
    }

    #[test]
    fn commands_are_tagged_by_type() {
        let json = serde_json::to_string(&UpdateCommand::SetAutoCheck { enabled: true }).unwrap();
        assert_eq!(json, r#"{"type":"set_auto_check","enabled":true}"#);
        let parsed: UpdateCommand = serde_json::from_str(r#"{"type":"check_now"}"#).unwrap();
        assert_eq!(parsed, UpdateCommand::CheckNow);
    }

    #[test]
    fn status_keeps_its_field_names() {
        let status = UpdateStatus {
            state: UpdateState::Downloading {
                version: "0.2.0".into(),
                percent: Some(5),
            },
            auto_check: true,
            manual_reason: None,
            relaunches: false,
            last_failure: None,
            manual_checks_only: false,
        };
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(
            json,
            r#"{"state":{"type":"downloading","version":"0.2.0","percent":5},"auto_check":true,"manual_reason":null,"relaunches":false,"last_failure":null,"manual_checks_only":false}"#
        );
        assert!(!status.has_update());
    }

    #[test]
    fn a_status_without_manual_checks_only_offers_automatic_checks() {
        let status: UpdateStatus = serde_json::from_str(
            r#"{"state":{"type":"idle"},"auto_check":true,"manual_reason":null,"relaunches":false,"last_failure":null}"#,
        )
        .unwrap();
        assert!(!status.manual_checks_only);
    }
}
