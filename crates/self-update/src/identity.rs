//! Who the app is: the names the updater shows, writes and expects.

/// The app that updates itself.
///
/// - `name` is the display name in messages to the user and in the user agent (`Demo`).
/// - `slug` names what the updater puts on disk and in arguments: the default release asset
///   names (`demo-macos-arm64.zip`, see [`crate::AssetNaming`]), the helper argument
///   `--demo-apply-update` and a probe file next to the installation.
/// - `bundle_identifier` (macOS only, required there) is the `CFBundleIdentifier` a
///   downloaded app bundle must have; a bundle of another app is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppIdentity {
    pub(crate) name: String,
    pub(crate) slug: String,
    pub(crate) bundle_identifier: Option<String>,
}

impl AppIdentity {
    /// The app with the display name `name` and the file name stem `slug`.
    ///
    /// # Panics
    ///
    /// If `slug` is empty, starts with `-` or holds anything other than ASCII letters, digits,
    /// `-` and `_`: it becomes part of file names and of a command line argument.
    #[must_use]
    pub fn new(name: impl Into<String>, slug: impl Into<String>) -> AppIdentity {
        let slug = slug.into();
        assert!(is_valid_slug(&slug), "invalid app slug {slug:?}");
        AppIdentity {
            name: name.into(),
            slug,
            bundle_identifier: None,
        }
    }

    /// Sets the macOS bundle identifier (`identifier` in `tauri.conf.json`).
    #[must_use]
    pub fn bundle_identifier(mut self, identifier: impl Into<String>) -> AppIdentity {
        self.bundle_identifier = Some(identifier.into());
        self
    }

    /// The display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file name stem.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }

    /// The first argument that turns the app into the swap helper, `--<slug>-apply-update`.
    #[must_use]
    pub fn apply_update_argument(&self) -> String {
        format!("--{}-apply-update", self.slug)
    }
}

fn is_valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && !slug.starts_with('-')
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// The neutral app of the tests.
#[cfg(test)]
pub(crate) fn demo() -> AppIdentity {
    AppIdentity::new("Demo", "demo").bundle_identifier("org.example.demo")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_helper_argument_after_the_slug() {
        assert_eq!(demo().apply_update_argument(), "--demo-apply-update");
        assert_eq!(demo().name(), "Demo");
        assert_eq!(demo().slug(), "demo");
    }

    #[test]
    fn accepts_only_file_name_safe_slugs() {
        for slug in ["demo", "my-app", "app_2"] {
            assert!(is_valid_slug(slug), "{slug}");
        }
        for slug in ["", "-x", "a b", "a/b", "../x", "ä"] {
            assert!(!is_valid_slug(slug), "{slug}");
        }
    }
}
