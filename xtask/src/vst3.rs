//! VST3 plugin bundling support.
//!
//! This module handles creating and installing VST3 plugin bundles on macOS.

use std::fs;
use std::path::Path;

use crate::build::bundle_version;
use crate::util::{install_bundle, shorten_path, uninstall_bundle, xml_text, BundleNames};

/// Where an installed bundle lives, relative to the home directory.
const INSTALL_DIR: &[&str] = &["Library", "Audio", "Plug-Ins", "VST3"];

/// Creates a VST3 bundle from a compiled dylib.
///
/// This creates the standard macOS VST3 bundle structure:
/// ```text
/// PluginName.vst3/
/// └── Contents/
///     ├── Info.plist
///     ├── PkgInfo
///     ├── MacOS/
///     │   └── PluginName (binary)
///     └── Resources/
/// ```
pub fn bundle_vst3(
    package: &str,
    target_dir: &Path,
    dylib_path: &Path,
    install: bool,
    workspace_root: &Path,
    verbose: bool,
) -> Result<(), String> {
    // Get the version of the plugin package.
    let package_info = crate::util::find_package(package, workspace_root)?;
    let version_string = bundle_version(&package_info.version)?;

    let names = BundleNames::detect(package, &package_info.dir)?;
    let bundle_name = names.vst3();
    let bundle_dir = target_dir.join(&bundle_name);

    // Create bundle directory structure
    let contents_dir = bundle_dir.join("Contents");
    let macos_dir = contents_dir.join("MacOS");
    let resources_dir = contents_dir.join("Resources");

    crate::status!("  Creating VST3 bundle...");
    crate::verbose!(verbose, "    Path: {}", bundle_dir.display());

    // Clean up existing bundle
    if bundle_dir.exists() {
        fs::remove_dir_all(&bundle_dir).map_err(|e| format!("Failed to remove old bundle: {}", e))?;
    }

    // Create directories
    fs::create_dir_all(&macos_dir).map_err(|e| format!("Failed to create MacOS dir: {}", e))?;
    fs::create_dir_all(&resources_dir)
        .map_err(|e| format!("Failed to create Resources dir: {}", e))?;

    // Copy dylib
    let plugin_binary = macos_dir.join(&names.binary_name);
    fs::copy(dylib_path, &plugin_binary)
        .map_err(|e| format!("Failed to copy dylib: {}", e))?;

    // Create Info.plist
    let info_plist = create_vst3_info_plist(&names, &version_string);
    fs::write(contents_dir.join("Info.plist"), info_plist)
        .map_err(|e| format!("Failed to write Info.plist: {}", e))?;

    // Create PkgInfo
    fs::write(contents_dir.join("PkgInfo"), "BNDL????")
        .map_err(|e| format!("Failed to write PkgInfo: {}", e))?;

    // Install if requested
    if install {
        install_vst3(&bundle_dir, &bundle_name, &names.bundle_id, verbose)?;
    } else {
        crate::status!("  {}", bundle_name);
    }

    Ok(())
}

/// Creates the Info.plist content for a VST3 bundle.
fn create_vst3_info_plist(names: &BundleNames, version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>English</string>
    <key>CFBundleExecutable</key>
    <string>{executable}</string>
    <key>CFBundleIdentifier</key>
    <string>{bundle_id}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>{name}</string>
    <key>CFBundlePackageType</key>
    <string>BNDL</string>
    <key>CFBundleSignature</key>
    <string>????</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
    <key>LSMinimumSystemVersion</key>
    <string>{min_os}</string>
</dict>
</plist>
"#,
        min_os = crate::util::MACOS_DEPLOYMENT_TARGET,
        executable = xml_text(&names.binary_name),
        name = xml_text(&names.file_name),
        bundle_id = names.bundle_id,
        version = version
    )
}

/// Installs a VST3 bundle to the user's plugin directory.
///
/// The bundle is copied to `~/Library/Audio/Plug-Ins/VST3/`.
fn install_vst3(bundle_dir: &Path, bundle_name: &str, bundle_id: &str, verbose: bool) -> Result<(), String> {
    let dest = install_bundle(bundle_dir, bundle_name, bundle_id, INSTALL_DIR, verbose)?;
    crate::status!("  {} -> {}", bundle_name, shorten_path(&dest));
    Ok(())
}

/// Removes an installed VST3 bundle with these names and returns whether there was one.
pub fn uninstall_vst3(names: &BundleNames) -> Result<bool, String> {
    uninstall_bundle(&names.vst3(), &names.bundle_id, INSTALL_DIR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plist_names_the_bundle_and_its_binary() {
        let names = BundleNames {
            file_name: "Cut, & Boost".to_string(),
            binary_name: "cut-boost".to_string(),
            bundle_id: "org.example.cut-boost".to_string(),
        };
        let plist = create_vst3_info_plist(&names, "1.2.3");
        for (key, value) in [
            ("CFBundleExecutable", "cut-boost"),
            ("CFBundleIdentifier", "org.example.cut-boost"),
            ("CFBundleName", "Cut, &amp; Boost"),
        ] {
            assert!(plist.contains(&format!("<key>{key}</key>\n    <string>{value}</string>")), "{key}: {plist}");
        }
    }
}
