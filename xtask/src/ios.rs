//! iOS app bundling.
//!
//! On iOS an Audio Unit ships inside an app. This module builds that app for
//! the simulator: the plugin as a framework, its AUv3 extension for hosts and
//! an app of its own that shows the plugin's editor and runs the plugin
//! between the microphone and the output.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::build::{clang_path_flags, clang_target_flags, get_version_info, IOS_SIMULATOR_TARGET};
use crate::util::{
    codesign_bundle, detect_app_settings, detect_au_component_info, detect_editor_background_color,
    detect_subcategories,
    xml_text, AuCodes, AuNames, BundleNames, PathExt, IOS_DEPLOYMENT_TARGET,
};
use crate::AppexPlistConfig;

/// The folder of the simulator's bundles inside the profile's target folder,
/// apart from the Mac's bundles of the same names.
pub const SIMULATOR_DIR: &str = "ios-simulator";

/// The app's own sources, generated into the build folder with the plugin's
/// config header next to them.
const APP_SOURCES: [(&str, &str); 4] = [
    ("BeamerApp.m", include_str!("ios_app/BeamerApp.m")),
    ("BeamerAppEngine.m", include_str!("ios_app/BeamerAppEngine.m")),
    ("BeamerAppEngine.h", include_str!("ios_app/BeamerAppEngine.h")),
    ("BeamerAppLog.h", include_str!("ios_app/BeamerAppLog.h")),
];

/// Creates the app of a plugin for the iOS simulator from its compiled
/// library.
///
/// An iOS bundle is flat: no `Contents`, no versions inside a framework.
/// ```text
/// PluginName.app/
/// ├── Info.plist
/// ├── PluginName                    (the app)
/// ├── Frameworks/
/// │   └── PluginNameAU.framework/
/// │       ├── Info.plist
/// │       └── PluginNameAU          (the plugin)
/// └── PlugIns/
///     └── PluginName.appex/
///         ├── Info.plist
///         └── PluginName            (the extension for hosts)
/// ```
pub fn bundle_ios_simulator(
    package: &str,
    target_dir: &Path,
    dylib_path: &Path,
    install: bool,
    workspace_root: &Path,
    verbose: bool,
) -> Result<(), String> {
    let package_info = crate::util::find_package(package, workspace_root)?;
    let path_flags = clang_path_flags(workspace_root)?;
    let target_flags = clang_target_flags(IOS_SIMULATOR_TARGET)?;
    let (version_string, version_int) = get_version_info(&package_info.version)?;

    let bundle_names = BundleNames::detect(package, &package_info.dir)?;
    let bundle_name = bundle_names.app();
    let executable_name = bundle_names.binary_name.as_str();
    let bundle_dir = target_dir.join(SIMULATOR_DIR).join(&bundle_name);

    crate::status!("  Creating iOS app (simulator)...");
    crate::verbose!(verbose, "    Path: {}", bundle_dir.display());

    if bundle_dir.exists() {
        fs::remove_dir_all(&bundle_dir).map_err(|e| format!("Failed to remove old bundle: {}", e))?;
    }

    let codes = AuCodes::detect(package, &package_info.dir);
    let names = AuNames::new(package, &codes);
    let (_, _, _, detected_plugin_name, detected_vendor_name, has_editor) =
        detect_au_component_info(&package_info.dir);
    let plugin_name = detected_plugin_name.as_deref().unwrap_or(&bundle_names.file_name);
    let system_keys = ios_plist_keys("iPhoneSimulator");

    // The framework: the plugin's library under an install name that the
    // app and the appex both find through their own search path. The two
    // sit at different depths of the bundle, so a name relative to the
    // loading binary cannot serve both.
    let framework_name = bundle_names.framework();
    let framework_bundle_id = format!("{}.framework", bundle_names.bundle_id);
    let frameworks_dir = bundle_dir.join("Frameworks");
    let framework_dir = frameworks_dir.join(format!("{}.framework", framework_name));
    fs::create_dir_all(&framework_dir).map_err(|e| format!("Failed to create framework dir: {}", e))?;
    let framework_binary = framework_dir.join(&framework_name);
    fs::copy(dylib_path, &framework_binary).map_err(|e| format!("Failed to copy dylib to framework: {}", e))?;
    let install_name = format!("@rpath/{0}.framework/{0}", framework_name);
    run(
        Command::new("install_name_tool").args(["-id", &install_name, framework_binary.to_str_safe()?]),
        "set the install name of the framework binary",
    )?;
    write(
        &framework_dir.join("Info.plist"),
        &framework_info_plist(&xml_text(&framework_name), &framework_bundle_id, &version_string, &system_keys),
    )?;

    // Sources that are generated per plugin.
    let gen_dir = workspace_root.join("target/au-gen").join(package).join("ios-app");
    fs::create_dir_all(&gen_dir).map_err(|e| format!("Failed to create the app's build dir: {}", e))?;

    // The appex: a stub that links the framework, started by the system's
    // extension entry point.
    crate::verbose!(verbose, "    Building appex executable...");
    let appex_dir = bundle_dir.join("PlugIns").join(format!("{}.appex", bundle_names.file_name));
    fs::create_dir_all(&appex_dir).map_err(|e| format!("Failed to create appex dir: {}", e))?;
    let appex_stub_path = gen_dir.join("appex_stub.m");
    write(&appex_stub_path, &crate::auv3::generate_appex_stub_source(package))?;
    run(
        Command::new("clang")
            .args(&target_flags)
            .args(&path_flags)
            .args(["-fobjc-arc", "-fmodules", "-fapplication-extension"])
            .args(["-framework", "Foundation"])
            .args(["-F", frameworks_dir.to_str_safe()?, "-framework", &framework_name])
            .args(["-Wl,-e,_NSExtensionMain", "-Wl,-rpath,@executable_path/../../Frameworks"])
            .args(["-o", appex_dir.join(executable_name).to_str_safe()?, appex_stub_path.to_str_safe()?]),
        "build the appex",
    )?;
    let appex_info_plist = crate::auv3::create_appex_info_plist(&AppexPlistConfig {
        bundle_id: &bundle_names.bundle_id,
        executable_name,
        codes: &codes,
        subcategories: &detect_subcategories(&package_info.dir),
        extension_class: &names.extension_class,
        framework_bundle_id: &framework_bundle_id,
        version_string: &version_string,
        version_int,
        plugin_name: detected_plugin_name.as_deref(),
        vendor_name: detected_vendor_name.as_deref(),
        has_editor,
        system_keys: &system_keys,
    });
    write(&appex_dir.join("Info.plist"), &appex_info_plist)?;

    // The app: its sources with the plugin's config header.
    crate::verbose!(verbose, "    Building app executable...");
    let needs_input = takes_audio_input(&codes.component_type);
    let background = detect_editor_background_color(&package_info.dir);
    let settings = detect_app_settings(&package_info.dir);
    // A plugin with an audio input is heard only when it says so: a
    // microphone next to a speaker feeds back.
    let output_audible = settings.audio_output.unwrap_or(!needs_input);
    write(
        &gen_dir.join("BeamerAppConfig.h"),
        &app_config_header(
            &bundle_names.bundle_id,
            plugin_name,
            &names.wrapper_class,
            &codes,
            background,
            output_audible,
            settings.keeps_screen_on,
        )?,
    )?;
    let mut sources: Vec<PathBuf> = Vec::new();
    for (name, source) in APP_SOURCES {
        let path = gen_dir.join(name);
        write(&path, source)?;
        if name.ends_with(".m") {
            sources.push(path);
        }
    }
    let mut clang = Command::new("clang");
    clang
        .args(&target_flags)
        .args(&path_flags)
        .args(["-fobjc-arc", "-fmodules"])
        .args(["-I", gen_dir.to_str_safe()?]);
    for framework in ["UIKit", "AVFoundation", "AudioToolbox", "CoreAudioKit", "Foundation"] {
        clang.args(["-framework", framework]);
    }
    clang
        .args(["-F", frameworks_dir.to_str_safe()?, "-framework", &framework_name])
        .arg("-Wl,-rpath,@executable_path/Frameworks")
        .args(["-o", bundle_dir.join(executable_name).to_str_safe()?]);
    for source in &sources {
        clang.arg(source);
    }
    run(&mut clang, "build the app")?;
    write(
        &bundle_dir.join("Info.plist"),
        &app_info_plist(
            &bundle_names,
            plugin_name,
            &version_string,
            &system_keys,
            needs_input.then(|| microphone_usage(plugin_name, settings.microphone_usage.as_deref())),
        ),
    )?;

    // Sign from the inside out. The simulator takes an ad hoc signature and
    // no entitlements.
    crate::verbose!(verbose, "    Signing...");
    codesign_bundle(&framework_dir, None, "Framework", verbose)?;
    codesign_bundle(&appex_dir, None, "Appex", verbose)?;
    codesign_bundle(&bundle_dir, None, "App", verbose)?;

    if install {
        install_on_simulator(&bundle_dir, &bundle_name, verbose)?;
    } else {
        crate::status!("  {}", bundle_name);
    }

    Ok(())
}

/// Whether the simulator can run what this Mac builds for it.
///
/// The build is for the simulator on Apple silicon. An Intel Mac runs
/// another simulator, which is not supported.
pub fn check_host() -> Result<(), String> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Ok(())
    } else {
        Err("an iOS simulator build needs a Mac with Apple silicon".to_string())
    }
}

/// Whether a plugin of this component type has an audio input: an effect
/// does, an instrument, a generator or a MIDI processor does not.
fn takes_audio_input(component_type: &str) -> bool {
    matches!(component_type, "aufx" | "aumf")
}

/// Run a command and fail with what it was for when it does.
fn run(command: &mut Command, what: &str) -> Result<(), String> {
    let status = command.status().map_err(|e| format!("Failed to {}: {}", what, e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Failed to {}", what))
    }
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content).map_err(|e| format!("Failed to write {}: {}", path.display(), e))
}

/// The Info.plist keys that name iOS as the system of a bundle, with the
/// oldest version it runs on and the devices it is for (iPhone and iPad).
/// The app, its appex and its framework carry the same ones: with another
/// device family in the appex the plugin shows on some devices only.
fn ios_plist_keys(platform: &str) -> String {
    format!(
        r#"    <key>CFBundleSupportedPlatforms</key>
    <array>
        <string>{platform}</string>
    </array>
    <key>MinimumOSVersion</key>
    <string>{IOS_DEPLOYMENT_TARGET}</string>
    <key>UIDeviceFamily</key>
    <array>
        <integer>1</integer>
        <integer>2</integer>
    </array>"#
    )
}

fn framework_info_plist(name: &str, bundle_id: &str, version: &str, system_keys: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>{name}</string>
    <key>CFBundleIdentifier</key>
    <string>{bundle_id}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>{name}</string>
    <key>CFBundlePackageType</key>
    <string>FMWK</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
{system_keys}
</dict>
</plist>
"#
    )
}

/// Why the app asks for the microphone: the plugin's own words
/// (`app.microphone_usage`), or a text that fits any plugin with an audio
/// input.
fn microphone_usage(plugin_name: &str, from_config: Option<&str>) -> String {
    match from_config {
        Some(usage) => usage.to_string(),
        None => format!("{plugin_name} uses the microphone as its audio input."),
    }
}

/// The Info.plist of the app: one scene without a storyboard (its delegate
/// is a class of BeamerApp.m), every orientation and, for a plugin with an
/// audio input, why it asks for the microphone.
fn app_info_plist(
    names: &BundleNames,
    plugin_name: &str,
    version: &str,
    system_keys: &str,
    microphone_usage: Option<String>,
) -> String {
    let display_name = xml_text(plugin_name);
    let executable_name = xml_text(&names.binary_name);
    let bundle_name = xml_text(&names.file_name);
    let bundle_id = &names.bundle_id;
    let microphone = match microphone_usage {
        Some(usage) => format!(
            "\n    <key>NSMicrophoneUsageDescription</key>\n    <string>{}</string>",
            xml_text(&usage)
        ),
        None => String::new(),
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>{executable_name}</string>
    <key>CFBundleIdentifier</key>
    <string>{bundle_id}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>{bundle_name}</string>
    <key>CFBundleDisplayName</key>
    <string>{display_name}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
{system_keys}
    <key>LSRequiresIPhoneOS</key>
    <true/>
    <key>UILaunchScreen</key>
    <dict/>
    <key>UIApplicationSceneManifest</key>
    <dict>
        <key>UIApplicationSupportsMultipleScenes</key>
        <false/>
        <key>UISceneConfigurations</key>
        <dict>
            <key>UIWindowSceneSessionRoleApplication</key>
            <array>
                <dict>
                    <key>UISceneConfigurationName</key>
                    <string>Default</string>
                    <key>UISceneDelegateClassName</key>
                    <string>BeamerAppSceneDelegate</string>
                </dict>
            </array>
        </dict>
    </dict>
    <key>UISupportedInterfaceOrientations</key>
    <array>
        <string>UIInterfaceOrientationPortrait</string>
        <string>UIInterfaceOrientationLandscapeLeft</string>
        <string>UIInterfaceOrientationLandscapeRight</string>
    </array>
    <key>UISupportedInterfaceOrientations~ipad</key>
    <array>
        <string>UIInterfaceOrientationPortrait</string>
        <string>UIInterfaceOrientationPortraitUpsideDown</string>
        <string>UIInterfaceOrientationLandscapeLeft</string>
        <string>UIInterfaceOrientationLandscapeRight</string>
    </array>{microphone}
</dict>
</plist>
"#
    )
}

/// A four-character code as the number Audio Unit descriptions hold.
fn fourcc_literal(code: &str) -> Result<String, String> {
    let bytes = code.as_bytes();
    if bytes.len() != 4 {
        return Err(format!("'{}' is not a four-character code", code));
    }
    Ok(format!("0x{:02x}{:02x}{:02x}{:02x}", bytes[0], bytes[1], bytes[2], bytes[3]))
}

/// The header that tells the app's sources which plugin they are for.
fn app_config_header(
    bundle_id: &str,
    plugin_name: &str,
    unit_class: &str,
    codes: &AuCodes,
    background: [u8; 3],
    output_audible: bool,
    keeps_screen_on: bool,
) -> Result<String, String> {
    let objc_bool = |value: bool| if value { "YES" } else { "NO" };
    // The plugin's build refuses a name with a line break or another
    // control character, which would end the define.
    let name = plugin_name.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!(
        r#"// DO NOT EDIT - Generated by xtask

// The plugin's name.
#define BEAMER_APP_NAME @"{name}"

// The plugin's AUAudioUnit subclass in its framework.
#define BEAMER_APP_UNIT_CLASS @"{unit_class}"

// The component the plugin registers as: '{component_type}', '{subtype}', '{manufacturer}'.
#define BEAMER_APP_COMPONENT_TYPE {component_type_literal}
#define BEAMER_APP_COMPONENT_SUBTYPE {subtype_literal}
#define BEAMER_APP_COMPONENT_MANUFACTURER {manufacturer_literal}

// The background color of the editor, each part from 0 to 255.
#define BEAMER_APP_BACKGROUND_RED {red}
#define BEAMER_APP_BACKGROUND_GREEN {green}
#define BEAMER_APP_BACKGROUND_BLUE {blue}

// Whether the plugin's output is heard. With an audio input only when the
// plugin asks for it: a microphone next to a speaker feeds back.
#define BEAMER_APP_OUTPUT_AUDIBLE {output_audible}

// Whether the screen stays on while the app shows.
#define BEAMER_APP_KEEPS_SCREEN_ON {keeps_screen_on}

// The subsystem of the plugin in the system log. The app logs under it too.
#define BEAMER_APP_LOG_SUBSYSTEM "{bundle_id}"
"#,
        component_type = codes.component_type,
        subtype = codes.subtype,
        manufacturer = codes.manufacturer,
        component_type_literal = fourcc_literal(&codes.component_type)?,
        subtype_literal = fourcc_literal(&codes.subtype)?,
        manufacturer_literal = fourcc_literal(&codes.manufacturer)?,
        red = background[0],
        green = background[1],
        blue = background[2],
        output_audible = objc_bool(output_audible),
        keeps_screen_on = objc_bool(keeps_screen_on),
    ))
}

/// Puts the app on the simulator that is running.
fn install_on_simulator(bundle_dir: &Path, bundle_name: &str, verbose: bool) -> Result<(), String> {
    crate::verbose!(verbose, "    Installing on the booted simulator...");
    let output = Command::new("xcrun")
        .args(["simctl", "install", "booted", bundle_dir.to_str_safe()?])
        .output()
        .map_err(|e| format!("Failed to run xcrun simctl: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "Could not install {} on the simulator: {}. Is a simulator running? Start one from Xcode or with xcrun simctl boot.",
            bundle_name,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    crate::status!("  {} -> booted simulator", bundle_name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes() -> AuCodes {
        AuCodes {
            component_type: "aufx".to_string(),
            subtype: "tune".to_string(),
            manufacturer: "Bmer".to_string(),
        }
    }

    fn bundle_names(package: &str, name: &str) -> BundleNames {
        BundleNames {
            file_name: name.to_string(),
            binary_name: name.to_string(),
            bundle_id: format!("com.beamer.{package}"),
        }
    }

    #[test]
    fn test_fourcc_literal() {
        assert_eq!(fourcc_literal("aufx").unwrap(), "0x61756678");
        assert_eq!(fourcc_literal("Bmer").unwrap(), "0x426d6572");
        assert!(fourcc_literal("toolong").is_err());
    }

    #[test]
    fn test_takes_audio_input() {
        assert!(takes_audio_input("aufx"));
        assert!(takes_audio_input("aumf"));
        assert!(!takes_audio_input("aumu"));
        assert!(!takes_audio_input("augn"));
        assert!(!takes_audio_input("aumi"));
    }

    #[test]
    fn test_app_config_header() {
        let header =
            app_config_header("com.beamer.tuner", "Say \"Tune\"", "BeamerTunerAuWrapper_00", &codes(), [23, 24, 25], false, true)
                .unwrap();
        // A quote in the name does not end the string.
        assert!(header.contains(r#"#define BEAMER_APP_NAME @"Say \"Tune\"""#));
        assert!(header.contains(r#"#define BEAMER_APP_UNIT_CLASS @"BeamerTunerAuWrapper_00""#));
        assert!(header.contains("#define BEAMER_APP_COMPONENT_TYPE 0x61756678"));
        assert!(header.contains("#define BEAMER_APP_BACKGROUND_GREEN 24"));
        assert!(header.contains("#define BEAMER_APP_OUTPUT_AUDIBLE NO"));
        assert!(header.contains("#define BEAMER_APP_KEEPS_SCREEN_ON YES"));
        assert!(header.contains(r#"#define BEAMER_APP_LOG_SUBSYSTEM "com.beamer.tuner""#));
    }

    #[test]
    fn test_app_info_plist_asks_for_the_microphone_only_with_an_input() {
        let keys = ios_plist_keys("iPhoneSimulator");
        let usage = microphone_usage("Beamer Tuner", None);
        assert_eq!(usage, "Beamer Tuner uses the microphone as its audio input.");
        let effect = app_info_plist(&bundle_names("tuner", "Beamer Tuner"), "Beamer Tuner", "1.0.0", &keys, Some(usage));
        assert!(effect.contains("NSMicrophoneUsageDescription"));
        assert!(effect.contains("<string>Beamer Tuner uses the microphone as its audio input.</string>"));
        assert!(effect.contains("<string>com.beamer.tuner</string>"));
        assert!(effect.contains("<string>iPhoneSimulator</string>"));
        assert!(effect.contains("<key>MinimumOSVersion</key>"));
        // The scene delegate is named as BeamerApp.m declares it.
        assert!(effect.contains("<string>BeamerAppSceneDelegate</string>"));
        assert!(include_str!("ios_app/BeamerApp.m").contains("@interface BeamerAppSceneDelegate"));

        let instrument = app_info_plist(&bundle_names("synthesizer", "Beamer Synthesizer"), "Beamer Synthesizer", "1.0.0", &keys, None);
        assert!(!instrument.contains("NSMicrophoneUsageDescription"));

        // The plugin's own words, escaped for the plist.
        let own = microphone_usage("Beamer Tuner", Some("Listens to guitars & basses."));
        let plist = app_info_plist(&bundle_names("tuner", "Beamer Tuner"), "Beamer Tuner", "1.0.0", &keys, Some(own));
        assert!(plist.contains("<string>Listens to guitars &amp; basses.</string>"));
    }

    #[test]
    fn test_plist_text_is_escaped() {
        let keys = ios_plist_keys("iPhoneSimulator");
        let plist = app_info_plist(&bundle_names("fx", "Cut & Boost"), "Cut & Boost", "1.0.0", &keys, None);
        assert!(plist.contains("<string>Cut &amp; Boost</string>"));
        assert!(!plist.contains("Cut & Boost"));
    }
}
