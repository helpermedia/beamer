//! # beamer-au
//!
//! Audio Unit implementation layer for the Beamer framework.
//!
//! This crate supports **both AUv2 and AUv3**: a `.component` bundle that implements the AUv2
//! API and an app extension (`.appex`) with an `AUAudioUnit` subclass. Both formats reach the
//! plugin through the same C-ABI bridge. It handles all the AU-specific details like:
//!
//! - Audio component registration and factory management
//! - C-ABI bridge that the native AUv2 and AUv3 wrappers call
//! - Parameter tree mapping with bidirectional KVO callbacks
//! - Render block creation with zero-allocation audio processing
//! - MIDI input/output extraction (both MIDI 1.0 and MIDI 2.0 UMP formats)
//! - Transport state extraction (playback, recording, cycling)
//! - Auxiliary bus support (sidechain inputs/outputs)
//! - State persistence (preset save/load)
//!
//! ## Features
//!
//! - **Audio Effects**: Full support for audio effect plugins with mono/stereo/multichannel
//! - **Instruments**: MIDI input handling for synthesizers and samplers
//! - **MIDI Effects**: Process and transform MIDI events
//! - **Sidechain**: Auxiliary input/output buses for ducking, vocoder, etc.
//! - **f32/f64**: Automatic sample format detection from host
//!
//! ## Architecture
//!
//! Uses a **hybrid Objective-C/Rust architecture**:
//! - **Native wrappers**: `cargo xtask bundle` generates them for each plugin from the templates
//!   in `xtask/src/au_codegen`. The AUv2 wrapper implements `AudioComponentPlugInInterface`, the
//!   AUv3 wrapper is an `AUAudioUnit` subclass (`Beamer<Name>AuWrapper_<codes>`)
//! - **Rust**: All DSP, parameters and plugin logic via C-ABI bridge functions
//!
//! ```text
//! User Plugin (implements beamer_core::Model)
//!        ↓
//! AuProcessor<P> (generic AU wrapper)
//!        ↓
//! Box<dyn AuPluginInstance> (type erasure)
//!        ↓
//! C-ABI bridge (src/bridge.rs ↔ objc/BeamerAuBridge.h)
//!        ↓
//! Generated wrapper (AUv2 plug-in interface or AUv3 AUAudioUnit subclass)
//!        ↓
//! AU host (Logic Pro, GarageBand, etc.)
//! ```
//!
//! ## Usage
//!
//! Plugins use this crate through the `beamer` crate. Its `#[beamer::export]`
//! attribute generates the `CONFIG` static from `Config.toml` and, when the
//! plugin's `au` feature is enabled, registers the plugin through
//! [`export_au!`]:
//!
//! ```rust,ignore
//! export_au!(CONFIG, MyPlugin);
//! ```
//!
//! ## Real-Time Safety
//!
//! The render path is designed for real-time audio processing:
//!
//! - **Zero allocation**: Pre-allocated buffer storage avoids heap allocations
//! - **Pre-allocated MIDI buffer**: 256 events capacity, no allocation during render
//! - **try_lock()**: Non-blocking mutex acquisition prevents priority inversion
//! - **Stack arrays**: Auxiliary bus pointers use compile-time sized arrays
//!
//! ## Platform Support
//!
//! This crate only has content on macOS and iOS. On other platforms it is
//! empty but still compiles, to allow cross-compilation checks.

#![cfg_attr(not(any(target_os = "macos", target_os = "ios")), allow(unused))]

/// Items for the systems that have Audio Units: macOS and iOS.
macro_rules! audio_unit_systems {
    ($($item:item)*) => {
        $(
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            $item
        )*
    };
}

// Force-link beamer-webview so its C-ABI symbols (beamer_webview_create, etc.)
// are available to the ObjC AU wrapper at link time.
audio_unit_systems! {
    extern crate beamer_webview;
}

// =============================================================================
// Platform-independent modules
// =============================================================================

pub mod config;
pub mod error;

// Re-exports
pub use config::FourCharCode;
pub use error::{PluginError, PluginResult};

// Re-export shared Config from beamer-core
pub use beamer_core::Config;

// =============================================================================
// Modules of the Audio Unit systems
// =============================================================================

audio_unit_systems! {
    pub mod bridge;
    pub mod buffer_storage;
    pub mod buffers;

    // Audio Unit channel layouts of the channel sets.
    mod channel_labels;
    pub mod error_helpers;
    pub mod export;
    pub mod factory;
    pub mod instance;
    pub mod lifecycle;
    mod objc_block;
    pub mod processor;
    pub mod render;
    mod shared_state;
    mod transport;

    // Re-exports of these modules.
    pub use beamer_core::{BusType, CachedBusConfig, CachedBusInfo};
    pub use error_helpers::{DEFAULT_CHANNEL_COUNT, DEFAULT_MAX_FRAMES, DEFAULT_SAMPLE_RATE};
    pub use instance::AuPluginInstance;
    pub use processor::AuProcessor;
    pub use render::{AuParameterEvent, ParameterEventBuffer};

    // C-ABI bridge exports for hybrid AU architecture.
    pub use bridge::{
        BeamerAuBusConfig, BeamerAuBusInfo, BeamerAuBusType, BeamerAuInstanceHandle,
        BeamerAuParameterInfo, BeamerAuPresetInfo, BeamerAuSampleFormat, BeamerInstanceHandle,
    };
    pub use transport::BeamerAuTransport;
}
