//! With Atrium's identity the updater keeps the contract of the Atrium releases that shipped it
//! built in: release asset names, the helper's arguments and the files in the data folder, so
//! an update staged by such a release is still applied (and reported) by a build on this
//! library.

use std::ffi::OsString;
use std::path::Path;

use crate::assets::{AssetNaming, Os, Packaging, Target};
use crate::helper::HelperPlan;
use crate::identity::AppIdentity;
use crate::store::{SwapResult, UpdaterFiles, UpdaterSettings};
use crate::swap::{new_update_path, old_update_path, partial_update_path};

fn atrium() -> AppIdentity {
    AppIdentity::new("Atrium", "atrium").bundle_identifier("org.fuchss.atrium")
}

#[test]
fn the_convention_gives_atriums_asset_names() {
    let cases = [
        (
            Os::MacOs,
            "aarch64",
            Packaging::AppBundle,
            "atrium-macos-arm64.zip",
        ),
        (
            Os::MacOs,
            "x86_64",
            Packaging::AppBundle,
            "atrium-macos-x86_64.zip",
        ),
        (
            Os::Linux,
            "x86_64",
            Packaging::AppImage,
            "atrium-linux-x86_64.AppImage",
        ),
        (
            Os::Linux,
            "aarch64",
            Packaging::AppImage,
            "atrium-linux-aarch64.AppImage",
        ),
        (
            Os::Linux,
            "x86_64",
            Packaging::Executable,
            "atrium-linux-x86_64",
        ),
        (
            Os::Linux,
            "aarch64",
            Packaging::Executable,
            "atrium-linux-aarch64",
        ),
        (
            Os::Windows,
            "x86_64",
            Packaging::Executable,
            "atrium-windows-x86_64.exe",
        ),
    ];
    for (os, arch, packaging, expected) in cases {
        let target = Target {
            os,
            arch,
            packaging,
        };
        let name = AssetNaming::default().asset_name(&atrium(), &target);
        assert_eq!(name.as_deref(), Some(expected), "{target:?}");
    }
}

#[test]
fn the_helper_arguments_keep_their_flag_and_order() {
    // Absolute on every platform, so the helper accepts them.
    let root = std::env::temp_dir();
    let install = root.join("Atrium.app");
    let updates_dir = root.join("Atrium").join("updates");
    let plan = HelperPlan {
        app_pid: 4711,
        install: install.clone(),
        updates_dir: updates_dir.clone(),
        version: "0.8.0".into(),
    };
    let expected: Vec<OsString> = vec![
        "--atrium-apply-update".into(),
        "4711".into(),
        install.clone().into_os_string(),
        updates_dir.into_os_string(),
        "0.8.0".into(),
    ];
    assert_eq!(plan.to_args(&atrium()), expected);
    let mut argv = vec![install.join("Contents/MacOS/atrium").into_os_string()];
    argv.extend(expected);
    assert_eq!(HelperPlan::from_args(&atrium(), argv), Some(Ok(plan)));
}

#[test]
fn the_siblings_of_the_installation_keep_their_names() {
    let install = Path::new("/home/u/Applications/Atrium.AppImage");
    let sibling = |name: &str| install.with_file_name(name);
    assert_eq!(
        new_update_path(install),
        sibling("Atrium.AppImage.new-update")
    );
    assert_eq!(
        old_update_path(install),
        sibling("Atrium.AppImage.old-update")
    );
    assert_eq!(
        partial_update_path(install),
        sibling("Atrium.AppImage.new-update.partial")
    );
}

#[test]
fn the_data_folder_files_keep_their_names_and_format() {
    let dir = tempfile::tempdir().unwrap();
    let files = UpdaterFiles::new(dir.path().to_path_buf());
    let updates = files.updates_dir();
    assert_eq!(updates, dir.path().join("updates"));
    assert_eq!(
        UpdaterFiles::result_file(&updates),
        updates.join("update-result.json")
    );
    assert_eq!(
        UpdaterFiles::helper_log(&updates),
        updates.join("helper.log")
    );

    std::fs::write(
        dir.path().join("updater.json"),
        r#"{"auto_check":false,"last_check_ms":42,"staged_version":"0.8.0"}"#,
    )
    .unwrap();
    let settings = UpdaterSettings {
        auto_check: false,
        last_check_ms: 42,
        staged_version: Some("0.8.0".into()),
    };
    assert_eq!(files.load_settings(), settings);
    files.save_settings(&settings).unwrap();
    let saved = std::fs::read_to_string(dir.path().join("updater.json")).unwrap();
    assert_eq!(
        saved,
        "{\n  \"auto_check\": false,\n  \"last_check_ms\": 42,\n  \"staged_version\": \"0.8.0\"\n}"
    );

    std::fs::create_dir_all(&updates).unwrap();
    std::fs::write(
        updates.join("update-result.json"),
        r#"{"success":false,"version":"0.8.0","message":"no"}"#,
    )
    .unwrap();
    let result = SwapResult {
        success: false,
        version: "0.8.0".into(),
        message: "no".into(),
    };
    assert_eq!(
        files.take_swap_report(),
        Some((Some(result), String::new()))
    );
}
