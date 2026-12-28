//! Build tooling for Beamer plugins.
//!
//! Usage: `cargo xtask bundle <package> [--vst3] [--auv2 | --auv2-separate] [--auv3] [--ios-simulator] [--arch <arch>] [--release] [--install] [--clean]`
//!
//! `cargo xtask uninstall <package> [--vst3] [--auv2] [--auv3]` removes an installed plugin.

mod auv2;
mod auv3;
mod build;
mod ios;
mod model_types;
mod util;
mod vst3;

use std::path::PathBuf;
use std::process::Command;

use util::{print_error, Arch, AuCodes, BundleNames};

// =============================================================================
// Configuration Structs
// =============================================================================

/// Configuration for creating appex Info.plist (AUv3)
pub struct AppexPlistConfig<'a> {
    /// The plugin's bundle identifier, the base of the appex's.
    pub bundle_id: &'a str,
    pub executable_name: &'a str,
    pub codes: &'a AuCodes,
    pub subcategories: &'a [String],
    pub extension_class: &'a str,
    pub framework_bundle_id: &'a str,
    pub version_string: &'a str,
    pub version_int: u32,
    pub plugin_name: Option<&'a str>,
    pub vendor_name: Option<&'a str>,
    pub has_editor: bool,
    /// The keys that name the system the appex runs on and its oldest
    /// version, as lines of the plist.
    pub system_keys: &'a str,
}

/// Configuration for creating AUv2 component Info.plist
pub struct ComponentPlistConfig<'a> {
    pub bundle_id: &'a str,
    pub executable_name: &'a str,
    pub codes: &'a AuCodes,
    pub subcategories: &'a [String],
    pub factory_name: &'a str,
    pub version_string: &'a str,
    pub version_int: u32,
    pub plugin_name: Option<&'a str>,
    pub vendor_name: Option<&'a str>,
}

/// Configuration for the bundle command
struct BundleConfig {
    package: String,
    release: bool,
    install: bool,
    clean: bool,
    build_vst3: bool,
    build_auv2: bool,
    /// Build the AUv2 as a separate plugin, so that it shows next to the
    /// AUv3 (see `util::separate_auv2_subtype`).
    build_auv2_separate: bool,
    build_auv3: bool,
    /// Build the plugin's app for the iOS simulator (see the `ios` module).
    build_ios_simulator: bool,
    arch: Arch,
    verbose: bool,
    /// Build with the diagnostics feature (see `beamer_core::diagnostics`).
    diagnostics: bool,
}

/// Configuration for the uninstall command.
struct UninstallConfig {
    package: String,
    auv2: bool,
    auv3: bool,
    vst3: bool,
    verbose: bool,
}

// =============================================================================
// UUID Generation
// =============================================================================

/// Generate a new UUID for plugin identification.
///
/// Outputs a UUID in the standard format: XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX
/// Use it as `vst3.id` in `Config.toml` to override the derived VST3 UUID.
fn generate_uuid() {
    let uuid = uuid::Uuid::new_v4();
    // Format as uppercase without braces, matching uuidgen output
    println!("{}", uuid.as_hyphenated().to_string().to_uppercase());
}

// =============================================================================
// Entry Point
// =============================================================================

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage();
        std::process::exit(1);
    }

    let command = &args[1];

    match command.as_str() {
        "generate-uuid" => {
            generate_uuid();
            return;
        }
        "uninstall" => {
            uninstall_command(&args);
            return;
        }
        "log" => {
            log_command(&args);
            return;
        }
        "model-types" => {
            model_types_command(&args);
            return;
        }
        "bundle" => {
            if args.len() < 3 || args[2].starts_with('-') {
                print_error("bundle command requires a package name");
                print_usage();
                std::process::exit(1);
            }
        }
        _ => {
            print_error(&format!("unknown command '{}'", command));
            print_usage();
            std::process::exit(1);
        }
    }

    let package = &args[2];
    let release = args.iter().any(|a| a == "--release");
    let install = args.iter().any(|a| a == "--install");
    let clean = args.iter().any(|a| a == "--clean");
    let verbose = args.iter().any(|a| a == "--verbose" || a == "-v");
    let build_vst3 = args.iter().any(|a| a == "--vst3");
    let build_auv2 = args.iter().any(|a| a == "--auv2");
    let build_auv2_separate = args.iter().any(|a| a == "--auv2-separate");
    let build_auv3 = args.iter().any(|a| a == "--auv3");
    let build_ios_simulator = args.iter().any(|a| a == "--ios-simulator");
    let diagnostics = args.iter().any(|a| a == "--diagnostics");

    // Check for unknown flags. Flags that take a value consume the next arg.
    let known_flags = [
        "--release", "--install", "--clean", "--verbose", "-v", "--vst3", "--auv2", "--auv2-separate", "--auv3", "--arch",
        "--diagnostics", "--ios-simulator",
    ];
    let value_flags = ["--arch"];
    let mut rest = args.iter().skip(3);
    while let Some(arg) = rest.next() {
        if value_flags.contains(&arg.as_str()) {
            // A following flag means the value is missing.
            if rest.next().is_none_or(|value| value.starts_with('-')) {
                print_error(&format!("'{}' requires a value", arg));
                print_usage();
                std::process::exit(1);
            }
            continue;
        }
        if arg.starts_with('-') && !known_flags.contains(&arg.as_str()) {
            print_error(&format!("unknown flag '{}'", arg));
            eprintln!("Known flags: {}", known_flags.join(", "));
            std::process::exit(1);
        } else if !arg.starts_with('-') {
            print_error(&format!("unexpected argument '{}'", arg));
            print_usage();
            std::process::exit(1);
        }
    }

    // Parse --arch flag
    let arch = args.windows(2)
        .find(|w| w[0] == "--arch")
        .map(|w| {
            Arch::from_str(&w[1]).unwrap_or_else(|| {
                print_error(&format!("unrecognized arch '{}'", w[1]));
                print_usage();
                std::process::exit(1);
            })
        })
        .unwrap_or(Arch::Native);

    // Require at least one format flag
    if !build_vst3 && !build_auv2 && !build_auv2_separate && !build_auv3 && !build_ios_simulator {
        print_error("at least one format flag is required (--auv2, --auv2-separate, --auv3, --vst3 or --ios-simulator)");
        print_usage();
        std::process::exit(1);
    }
    if build_auv2 && build_auv2_separate {
        print_error("--auv2 and --auv2-separate build the same format: use one of them");
        std::process::exit(1);
    }

    let config = BundleConfig {
        package: package.to_string(),
        release,
        install,
        clean,
        verbose,
        build_vst3,
        build_auv2,
        build_auv2_separate,
        build_auv3,
        build_ios_simulator,
        arch,
        diagnostics,
    };

    if let Err(e) = bundle(&config) {
        print_error(&e);
        std::process::exit(1);
    }
}

/// Parses the arguments of the uninstall command and runs it.
fn uninstall_command(args: &[String]) {
    let package = match args.get(2) {
        Some(package) if !package.starts_with('-') => package,
        _ => {
            print_error("uninstall command requires a package name");
            print_usage();
            std::process::exit(1);
        }
    };

    let known_flags = ["--auv2", "--auv2-separate", "--auv3", "--vst3", "--verbose", "-v"];
    for arg in args.iter().skip(3) {
        if arg.starts_with('-') && !known_flags.contains(&arg.as_str()) {
            print_error(&format!("unknown flag '{}'", arg));
            eprintln!("Known flags: {}", known_flags.join(", "));
            std::process::exit(1);
        } else if !arg.starts_with('-') {
            print_error(&format!("unexpected argument '{}'", arg));
            print_usage();
            std::process::exit(1);
        }
    }

    // Either flag removes both kinds of AUv2.
    let auv2 = args.iter().any(|a| a == "--auv2" || a == "--auv2-separate");
    let auv3 = args.iter().any(|a| a == "--auv3");
    let vst3 = args.iter().any(|a| a == "--vst3");

    // Without a format flag, every format is uninstalled.
    let all = !auv2 && !auv3 && !vst3;

    let config = UninstallConfig {
        package: package.to_string(),
        auv2: auv2 || all,
        auv3: auv3 || all,
        vst3: vst3 || all,
        verbose: args.iter().any(|a| a == "--verbose" || a == "-v"),
    };

    if let Err(e) = uninstall(&config) {
        print_error(&e);
        std::process::exit(1);
    }
}

fn model_types_command(args: &[String]) {
    let package = match args.get(2) {
        Some(package) if !package.starts_with('-') => package,
        _ => {
            print_error("model-types command requires a package name");
            print_usage();
            std::process::exit(1);
        }
    };
    let verbose = match &args[3..] {
        [] => false,
        [flag] if flag == "--verbose" || flag == "-v" => true,
        [arg, ..] => {
            print_error(&format!("unexpected argument '{}'", arg));
            print_usage();
            std::process::exit(1);
        }
    };
    let result = get_workspace_root().and_then(|workspace_root| {
        let package_info = util::find_package(package, &workspace_root)?;
        if !beamer_utils::web_ui::has_typed_web_ui(&package_info.dir) {
            return Err(format!("{} has no typed web UI (webview/package.json)", package));
        }
        model_types::write(
            package,
            &package_info.dir,
            &workspace_root,
            build::current_target(),
            None,
            build::debug_rustflags().as_deref(),
            verbose,
        )
    });
    if let Err(e) = result {
        print_error(&e);
        std::process::exit(1);
    }
}

fn log_command(args: &[String]) {
    let package = match args.get(2) {
        Some(package) if !package.starts_with('-') => package,
        _ => {
            print_error("log command requires a package name");
            print_usage();
            std::process::exit(1);
        }
    };
    // `--last <time>` shows what was logged in that time instead of
    // following the log.
    let last = match &args[3..] {
        [] => None,
        [flag, time] if flag == "--last" && is_log_time(time) => Some(time.as_str()),
        [flag, ..] if flag == "--last" => {
            print_error("'--last' requires a time such as 30s, 10m or 2h");
            std::process::exit(1);
        }
        [arg, ..] => {
            print_error(&format!("unexpected argument '{}'", arg));
            print_usage();
            std::process::exit(1);
        }
    };
    if !cfg!(target_os = "macos") {
        print_error("the log command reads the macOS system log and runs on macOS only");
        std::process::exit(1);
    }

    // The subsystem a plugin with `log_level` in its Config.toml logs under.
    // A bundle identifier has no quote that would end the predicate below.
    let names = get_workspace_root()
        .and_then(|workspace_root| util::find_package(package, &workspace_root))
        .and_then(|package_info| BundleNames::detect(package, &package_info.dir));
    let subsystem = match names {
        Ok(names) => names.bundle_id,
        Err(e) => {
            print_error(&e);
            std::process::exit(1);
        }
    };
    let mut command = std::process::Command::new("/usr/bin/log");
    match last {
        Some(time) => {
            eprintln!("Showing the log messages of {} of the last {}.", subsystem, time);
            command.args(["show", "--last", time, "--info", "--debug"]);
        }
        None => {
            eprintln!("Showing the log messages of {} as they come (Ctrl+C to stop).", subsystem);
            command.args(["stream", "--level", "debug"]);
        }
    }
    eprintln!("The plugin logs only with log_level set in its Config.toml or in a diagnostics build.");
    let status = command
        .args(["--style", "compact", "--predicate"])
        .arg(format!("subsystem == \"{}\"", subsystem))
        .status();
    match status {
        Ok(status) if status.success() => {}
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(e) => {
            print_error(&format!("could not run /usr/bin/log: {}", e));
            std::process::exit(1);
        }
    }
}

/// Whether `time` is a time for `log show --last`: a number with s, m, h
/// or d.
fn is_log_time(time: &str) -> bool {
    match time.char_indices().last() {
        Some((index, unit)) if "smhd".contains(unit) => {
            index > 0 && time[..index].chars().all(|c| c.is_ascii_digit())
        }
        _ => false,
    }
}

fn print_usage() {
    eprintln!("Usage: cargo xtask <command> [options]");
    eprintln!();
    eprintln!("Commands:");
    eprintln!("  generate-uuid                 Generate a new UUID for plugin identification");
    eprintln!("  bundle <package> [options]    Build and bundle a plugin");
    eprintln!("  uninstall <package> [formats] Remove an installed plugin");
    eprintln!("  model-types <package> [-v]    Write the model's types into the plugin's typed page");
    eprintln!("                                (webview/src/model-types.ts); bundle writes them too");
    eprintln!("  log <package> [--last <time>] Show the log messages of a plugin as they come (macOS),");
    eprintln!("                                or those of the last 30s, 10m, 2h or 1d");
    eprintln!();
    eprintln!("Formats (bundle requires at least one):");
    eprintln!("  --auv2    Build AUv2 .component bundle (simple distribution, works with all DAWs)");
    eprintln!("  --auv2-separate");
    eprintln!("            Build the AUv2 as a plugin of its own, to test it next to the AUv3:");
    eprintln!("            named \"<name> AUv2\", the plugin code with its last character");
    eprintln!("            replaced by 2, bundle \"<name> AUv2.component\"");
    eprintln!("  --auv3    Build AUv3 .app/.appex bundle (App Store distribution)");
    eprintln!("  --vst3    Build VST3 bundle");
    eprintln!("  --ios-simulator");
    eprintln!("            Build the plugin's iOS app for the simulator: the plugin with its");
    eprintln!("            editor as an app, with the AUv3 extension for hosts inside.");
    eprintln!("            Always arm64, whatever --arch says.");
    eprintln!();
    eprintln!("Architecture:");
    eprintln!("  --arch <arch>  Target architecture (default: native)");
    eprintln!("                 native    - Current machine's architecture only (fastest builds)");
    eprintln!("                 universal - x86_64 + arm64 (for distribution)");
    eprintln!("                 arm64     - Apple Silicon only");
    eprintln!("                 x86_64    - Intel only");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --release    Build in release mode");
    eprintln!("  --install    Install to system plugin directories");
    eprintln!("               AUv2: ~/Library/Audio/Plug-Ins/Components/");
    eprintln!("               AUv3: ~/Applications/");
    eprintln!("               VST3: ~/Library/Audio/Plug-Ins/VST3/");
    eprintln!("               iOS simulator: the simulator that is running");
    eprintln!("  --clean      Force a rebuild of the plugin before building");
    eprintln!("               Removes its build artifacts, generated AU ObjC code and previous bundles.");
    eprintln!("               Normally not needed: use it when a change isn't being picked up.");
    eprintln!("  --verbose    Show detailed build output (default: quiet). Short form: -v");
    eprintln!("  --diagnostics");
    eprintln!("               Build for testing in a host: the plugin measures what the host");
    eprintln!("               does (levels, in place, clicks, buses, MIDI) and writes it to");
    eprintln!("               the system log. Read it with cargo xtask log <package>.");
    eprintln!("               Bundle again without the flag for a normal build.");
    eprintln!();
    eprintln!("Uninstall:");
    eprintln!("  Removes what --install copied to the plugin directories. After removing");
    eprintln!("  an Audio Unit it refreshes the Audio Unit registry.");
    eprintln!("  Takes the format flags and --verbose. Without a format flag it removes");
    eprintln!("  every format. --auv2 and --auv2-separate both remove both kinds of AUv2.");
    eprintln!();
    eprintln!("Examples:");
    eprintln!("  cargo xtask bundle gain --auv2 --release --install");
    eprintln!("  cargo xtask bundle gain --auv3 --release --install");
    eprintln!("  cargo xtask bundle gain --vst3 --release --install");
    eprintln!("  cargo xtask bundle gain --auv2 --auv3 --arch universal    # Both AU formats");
    eprintln!("  cargo xtask bundle gain --auv2 --vst3 --arch universal    # AUv2 + VST3");
    eprintln!("  cargo xtask bundle gain --auv2-separate --auv3 --install  # Both AU formats to test");
    eprintln!("  cargo xtask uninstall gain                                # Every format");
    eprintln!("  cargo xtask uninstall gain --auv3                         # AUv3 only");
    eprintln!("  cargo xtask bundle compressor --auv2 --install --diagnostics");
    eprintln!("  cargo xtask model-types compressor                        # Its page's types");
    eprintln!("  cargo xtask log gain                                      # Its log messages");
    eprintln!("  cargo xtask log compressor --last 10m                     # Those of the last 10 minutes");
}

// =============================================================================
// Bundle Orchestration
// =============================================================================

fn bundle(config: &BundleConfig) -> Result<(), String> {
    let arch_str = match config.arch {
        Arch::Native => "native",
        Arch::Universal => "universal",
        Arch::Arm64 => "arm64",
        Arch::X86_64 => "x86_64",
    };
    let profile_str = if config.release { "release" } else { "debug" };
    let diagnostics_str = if config.diagnostics { ", diagnostics" } else { "" };
    status!("Bundling {} ({}, {}{})...", config.package, profile_str, arch_str, diagnostics_str);

    // Before anything is built: a format this machine cannot build.
    if config.build_ios_simulator {
        ios::check_host()?;
    }

    // Get workspace root
    let workspace_root = get_workspace_root()?;

    // Find the plugin package, wherever it sits in the workspace.
    let package_info = util::find_package(&config.package, &workspace_root)?;

    // Clean build caches if requested
    if config.clean {
        build::clean_build_caches(&workspace_root, config)?;
    }

    // Write the model's types into a typed page first: its check reads
    // them. A test build for this machine, sharing a debug bundle's
    // artifacts.
    let builds_au = config.build_auv2 || config.build_auv2_separate || config.build_auv3 || config.build_ios_simulator;
    let first_format = if builds_au {
        build::Format::Auv2
    } else {
        build::Format::Vst3
    };
    model_types::write(
        &config.package,
        &package_info.dir,
        &workspace_root,
        build::current_target(),
        Some(first_format.feature()),
        build::debug_rustflags().as_deref(),
        config.verbose,
    )?;

    // Build webview assets (must happen before cargo build so dist/ exists
    // for proc macro). With a dev server the page is not embedded, so its
    // check reports errors without failing the bundle.
    let check = if std::env::var_os(beamer_utils::web_ui::DEV_URL_VAR).is_some() {
        model_types::CheckMode::Report
    } else {
        model_types::CheckMode::Fail
    };
    build::build_webview(&package_info.dir, check, config.verbose)?;

    // The export macro finds the web UI by the same rule. Its stamp goes to
    // the build, so that a web UI that changed expands the plugin again.
    let web_ui_stamp = beamer_utils::web_ui::stamp(util::detect_web_ui(&package_info.dir)?.as_ref());

    // Determine paths
    let target_dir = workspace_root.join("target").join(profile_str);

    // Each format gets a library of its own: the AUv2 and the AUv3 library
    // differ in their Objective-C classes. A library is bundled before the
    // next build replaces it.
    let build_library = |format: build::Format| {
        if config.arch == Arch::Universal {
            build::build_universal(
                &config.package,
                config.release,
                config.diagnostics,
                &workspace_root,
                format,
                &web_ui_stamp,
                config.verbose,
            )
        } else {
            build::build_native(
                &config.package,
                config.release,
                config.diagnostics,
                &workspace_root,
                format,
                config.arch,
                &web_ui_stamp,
                config.verbose,
            )
        }
    };

    // Build and bundle AU (macOS only).
    if (config.build_auv2 || config.build_auv2_separate) && cfg!(target_os = "macos") {
        let dylib_path = build_library(build::Format::Auv2)?;
        auv2::bundle_auv2(
            &config.package,
            &target_dir,
            &dylib_path,
            config.install,
            config.diagnostics,
            config.build_auv2_separate,
            &workspace_root,
            config.arch,
            config.verbose,
        )?;
    }
    if config.build_auv3 && cfg!(target_os = "macos") {
        let dylib_path = build_library(build::Format::Auv3)?;
        auv3::bundle_auv3(&config.package, &target_dir, &dylib_path, config.install, &workspace_root, config.arch, config.verbose)?;
    }

    // Build and bundle the iOS app for the simulator: the AUv3 library of
    // another target, in a bundle of its own.
    if config.build_ios_simulator {
        let dylib_path = build::build_for_target(
            &config.package,
            config.release,
            config.diagnostics,
            &workspace_root,
            build::Format::Auv3,
            build::IOS_SIMULATOR_TARGET,
            &web_ui_stamp,
            config.verbose,
        )?;
        ios::bundle_ios_simulator(
            &config.package,
            &target_dir,
            &dylib_path,
            config.install,
            &workspace_root,
            config.verbose,
        )?;
    }

    // Build and bundle VST3
    if config.build_vst3 {
        let dylib_path = build_library(build::Format::Vst3)?;
        vst3::bundle_vst3(&config.package, &target_dir, &dylib_path, config.install, &workspace_root, config.verbose)?;
    }

    if config.diagnostics {
        status!(
            "Diagnostics build: read what it measures with cargo xtask log {}. Bundle again without --diagnostics for a normal build.",
            config.package
        );
    }

    Ok(())
}

// =============================================================================
// Uninstall
// =============================================================================

fn uninstall(config: &UninstallConfig) -> Result<(), String> {
    let package_info = util::find_package(&config.package, &get_workspace_root()?)?;
    let names = BundleNames::detect(&config.package, &package_info.dir)?;

    status!("Uninstalling {}...", config.package);

    let mut removed_au = false;
    let result = (|| {
        if config.auv2 {
            removed_au |= auv2::uninstall_auv2(&names)?;
        }
        if config.auv3 {
            removed_au |= auv3::uninstall_auv3(&names)?;
        }
        if config.vst3 {
            vst3::uninstall_vst3(&names)?;
        }
        Ok(())
    })();

    // Hosts keep listing a removed Audio Unit until the registry rescans.
    // This also has to happen when a later format could not be removed.
    if removed_au {
        util::refresh_au_registry(config.verbose);
        verbose!(config.verbose, "    Audio Unit cache refreshed");
    }

    result
}

fn get_workspace_root() -> Result<PathBuf, String> {
    let output = Command::new("cargo")
        .args(["locate-project", "--workspace", "--message-format=plain"])
        .output()
        .map_err(|e| format!("Failed to locate workspace: {}", e))?;

    if !output.status.success() {
        return Err("Failed to locate workspace".to_string());
    }

    let cargo_toml = String::from_utf8_lossy(&output.stdout);
    let path = PathBuf::from(cargo_toml.trim());
    path.parent()
        .map(|p| p.to_path_buf())
        .ok_or_else(|| "Invalid workspace path".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_times() {
        for time in ["30s", "10m", "2h", "1d", "120m"] {
            assert!(is_log_time(time), "{time}");
        }
        for time in ["", "m", "10", "10x", "-10m", "1.5h", "10 m"] {
            assert!(!is_log_time(time), "{time}");
        }
    }
}
