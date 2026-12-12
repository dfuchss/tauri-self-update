//! Which release asset belongs to a machine.

use crate::identity::AppIdentity;
use crate::native;

/// An operating system the updater runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Os {
    /// macOS.
    MacOs,
    /// Linux.
    Linux,
    /// Windows.
    Windows,
}

/// How the app is shipped, which decides what the release file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Packaging {
    /// An app bundle (macOS), released as a zip of the `.app` folder.
    AppBundle,
    /// An `AppImage` (Linux).
    AppImage,
    /// The program file itself: the plain binary on Linux, the `.exe` on Windows.
    Executable,
}

/// The machine and packaging a release asset is picked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Target {
    /// The operating system.
    pub os: Os,
    /// The CPU architecture as Rust names it (`std::env::consts::ARCH`: `x86_64`, `aarch64`).
    pub arch: &'static str,
    /// How the running app is packaged.
    pub packaging: Packaging,
}

impl Target {
    /// The running app: this machine and, on Linux, whether it runs as an `AppImage`.
    #[must_use]
    pub fn current() -> Target {
        Target {
            os: native::OS,
            arch: std::env::consts::ARCH,
            packaging: native::current_packaging(),
        }
    }
}

/// Names the release asset for a [`Target`].
///
/// The default convention, for the slug `demo`:
///
/// | target | asset |
/// |---|---|
/// | macOS `aarch64` / `x86_64` | `demo-macos-arm64.zip` / `demo-macos-x86_64.zip` |
/// | Linux `AppImage` | `demo-linux-<arch>.AppImage` |
/// | Linux executable | `demo-linux-<arch>` |
/// | Windows | `demo-windows-<arch>.exe` |
///
/// Only `x86_64` and `aarch64` have names. A release without the asset is only announced, so
/// a name the release does not have is harmless. Other names come from
/// [`AssetNaming::custom`].
#[derive(Debug, Clone, Copy, Default)]
pub struct AssetNaming(Naming);

#[derive(Debug, Clone, Copy, Default)]
enum Naming {
    #[default]
    Convention,
    Custom(fn(&Target) -> Option<String>),
}

impl AssetNaming {
    /// Names assets with `name`; `None` means the app ships nothing for that target.
    #[must_use]
    pub fn custom(name: fn(&Target) -> Option<String>) -> AssetNaming {
        AssetNaming(Naming::Custom(name))
    }

    /// The release asset of `app` for `target`, if it ships one.
    #[must_use]
    pub fn asset_name(&self, app: &AppIdentity, target: &Target) -> Option<String> {
        match self.0 {
            Naming::Convention => conventional_name(&app.slug, target),
            Naming::Custom(name) => name(target),
        }
    }
}

fn conventional_name(slug: &str, target: &Target) -> Option<String> {
    if !matches!(target.arch, "x86_64" | "aarch64") {
        return None;
    }
    let arch = target.arch;
    match (target.os, target.packaging) {
        (Os::MacOs, Packaging::AppBundle) => {
            // macOS calls aarch64 arm64.
            let arch = if arch == "aarch64" { "arm64" } else { arch };
            Some(format!("{slug}-macos-{arch}.zip"))
        }
        (Os::Linux, Packaging::AppImage) => Some(format!("{slug}-linux-{arch}.AppImage")),
        (Os::Linux, Packaging::Executable) => Some(format!("{slug}-linux-{arch}")),
        (Os::Windows, Packaging::Executable) => Some(format!("{slug}-windows-{arch}.exe")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::demo;

    fn target(os: Os, arch: &'static str, packaging: Packaging) -> Target {
        Target {
            os,
            arch,
            packaging,
        }
    }

    #[test]
    fn the_convention_names_assets_after_the_slug() {
        let cases = [
            (
                Os::MacOs,
                "aarch64",
                Packaging::AppBundle,
                "demo-macos-arm64.zip",
            ),
            (
                Os::MacOs,
                "x86_64",
                Packaging::AppBundle,
                "demo-macos-x86_64.zip",
            ),
            (
                Os::Linux,
                "x86_64",
                Packaging::AppImage,
                "demo-linux-x86_64.AppImage",
            ),
            (
                Os::Linux,
                "aarch64",
                Packaging::Executable,
                "demo-linux-aarch64",
            ),
            (
                Os::Windows,
                "x86_64",
                Packaging::Executable,
                "demo-windows-x86_64.exe",
            ),
        ];
        for (os, arch, packaging, expected) in cases {
            let name = AssetNaming::default().asset_name(&demo(), &target(os, arch, packaging));
            assert_eq!(name.as_deref(), Some(expected));
        }
    }

    #[test]
    fn the_convention_has_no_name_for_other_machines() {
        let cases = [
            target(Os::Linux, "riscv64", Packaging::AppImage),
            target(Os::MacOs, "aarch64", Packaging::Executable),
            target(Os::Windows, "x86_64", Packaging::AppImage),
        ];
        for target in cases {
            assert_eq!(AssetNaming::default().asset_name(&demo(), &target), None);
        }
    }

    #[test]
    fn custom_names_come_from_the_function() {
        let naming = AssetNaming::custom(|target| {
            (target.os == Os::Linux).then(|| format!("demo-{}.tar", target.arch))
        });
        let linux = target(Os::Linux, "x86_64", Packaging::Executable);
        assert_eq!(
            naming.asset_name(&demo(), &linux).as_deref(),
            Some("demo-x86_64.tar")
        );
        let mac = target(Os::MacOs, "x86_64", Packaging::AppBundle);
        assert_eq!(naming.asset_name(&demo(), &mac), None);
    }

    #[test]
    fn the_current_target_is_this_machine() {
        let current = Target::current();
        assert_eq!(current.os, native::OS);
        assert_eq!(current.arch, std::env::consts::ARCH);
    }
}
