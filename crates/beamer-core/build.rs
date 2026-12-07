//! Build script for beamer-core: the bridge to the system log of macOS and
//! iOS.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/os_log.c");

    // Build scripts run on the host, where `cfg` checks the host OS, so decide
    // by the compile target instead.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "macos" && target_os != "ios" {
        return;
    }

    cc::Build::new().file("src/os_log.c").compile("beamer_os_log");
}
