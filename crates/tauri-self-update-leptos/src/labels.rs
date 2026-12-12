//! The texts of the updates section.

/// The texts of [`crate::UpdatesSection`]. Templates may hold `{app}` (the app's display name)
/// and, where it makes sense, `{version}`, `{percent}`, `{message}`, `{reason}` or `{failure}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    /// The app's display name, for `{app}`.
    pub app_name: String,
    /// Heading of the section.
    pub title: String,
    /// Label of the status row.
    pub status: String,
    /// Nothing checked yet.
    pub idle: String,
    /// A check is running.
    pub checking: String,
    /// The running version is the latest.
    pub up_to_date: String,
    /// `{version}` is available.
    pub available: String,
    /// `{version}` is downloading, at `{percent}`.
    pub downloading_percent: String,
    /// `{version}` is downloading, progress unknown.
    pub downloading: String,
    /// `{version}` is ready to install.
    pub ready: String,
    /// The update failed with `{message}`.
    pub failed: String,
    /// Apply button of an app that starts again by itself.
    pub restart_and_update: String,
    /// Apply button of an app that has to be opened again.
    pub quit_and_update: String,
    /// What the apply button does when the app starts again by itself.
    pub restart_note: String,
    /// What the apply button does when the app has to be opened again.
    pub quit_note: String,
    /// Button that checks for updates.
    pub check_now: String,
    /// Button that opens the release page.
    pub release_notes: String,
    /// Label of the automatic-check switch.
    pub auto_check: String,
    /// Hint of the automatic-check switch.
    pub auto_check_hint: String,
    /// The app cannot update itself here, for `{reason}`.
    pub manual: String,
    /// The last update was not installed, for `{failure}`.
    pub last_failure: String,
}

impl Labels {
    /// The English texts for the app called `app_name`.
    #[must_use]
    pub fn english(app_name: impl Into<String>) -> Self {
        let text = |text: &str| text.to_owned();
        Labels {
            app_name: app_name.into(),
            title: text("Updates"),
            status: text("Status"),
            idle: text("Not checked yet."),
            checking: text("Checking for updates\u{2026}"),
            up_to_date: text("{app} is up to date."),
            available: text("{app} {version} is available."),
            downloading_percent: text("Downloading {app} {version}\u{2026} {percent}\u{a0}%"),
            downloading: text("Downloading {app} {version}\u{2026}"),
            ready: text("{app} {version} is ready to install."),
            failed: text("Update failed: {message}"),
            restart_and_update: text("Restart and update"),
            quit_and_update: text("Quit and update"),
            restart_note: text(
                "{app} quits, replaces itself with the new version and starts again.",
            ),
            quit_note: text(
                "{app} quits and replaces itself with the new version; open it again afterwards.",
            ),
            check_now: text("Check now"),
            release_notes: text("Release notes"),
            auto_check: text("Check automatically"),
            auto_check_hint: text("On startup and every six hours."),
            manual: text("{reason} Download new versions from the release page."),
            last_failure: text("The last update was not installed ({failure})."),
        }
    }

    /// Fills the `{app}` and the other `values` into `template`.
    pub(crate) fn fill(&self, template: &str, values: &[(&str, &str)]) -> String {
        values.iter().fold(
            template.replace("{app}", &self.app_name),
            |text, (key, value)| text.replace(&format!("{{{key}}}"), value),
        )
    }
}

impl Default for Labels {
    /// The English texts for an app called "The app".
    fn default() -> Self {
        Labels::english("The app")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_app_name_and_the_values() {
        let labels = Labels::english("Demo");
        assert_eq!(
            labels.fill(&labels.available, &[("version", "1.2.3")]),
            "Demo 1.2.3 is available."
        );
    }

    #[test]
    fn the_default_is_english() {
        assert_eq!(Labels::default(), Labels::english("The app"));
    }
}
