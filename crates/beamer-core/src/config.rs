//! Plugin configuration.
//!
//! This module provides unified plugin configuration that covers shared
//! metadata and format-specific identifiers (AU four-char codes, VST3 UIDs).
//!
//! # Example
//!
//! Plugins normally do not write a `Config` by hand: `#[beamer::export]`
//! generates the `CONFIG` static from `Config.toml`. Written out, it looks
//! like this:
//!
//! ```ignore
//! use beamer_core::{Config, config::Category};
//!
//! pub static CONFIG: Config = Config::new("My Plugin", Category::Effect, "Mfgr", "plgn")
//!     .with_vendor("My Company")
//!     .with_version(env!("CARGO_PKG_VERSION"));
//! ```

// =========================================================================
// FourCharCode
// =========================================================================

/// Four-character code (FourCC) for AU identifiers.
///
/// Used for manufacturer codes and subtype codes in AU registration.
/// Must be exactly 4 ASCII characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FourCharCode(pub [u8; 4]);

impl FourCharCode {
    /// Create a new FourCharCode from a 4-byte array.
    ///
    /// # Panics
    /// Debug builds will panic if any byte is not ASCII.
    pub const fn new(bytes: &[u8; 4]) -> Self {
        debug_assert!(bytes[0].is_ascii(), "FourCC bytes must be ASCII");
        debug_assert!(bytes[1].is_ascii(), "FourCC bytes must be ASCII");
        debug_assert!(bytes[2].is_ascii(), "FourCC bytes must be ASCII");
        debug_assert!(bytes[3].is_ascii(), "FourCC bytes must be ASCII");
        Self(*bytes)
    }

    /// Get the FourCC as a 32-bit value (big-endian).
    pub const fn as_u32(&self) -> u32 {
        u32::from_be_bytes(self.0)
    }

    /// Get the FourCC as a string slice.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("????")
    }

    /// Get the raw bytes.
    pub const fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }
}

impl std::fmt::Display for FourCharCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Macro for creating FourCharCode at compile time with validation.
///
/// # Example
///
/// ```ignore
/// use beamer_core::fourcc;
///
/// const MANUFACTURER: FourCharCode = fourcc!(b"Demo");
/// const SUBTYPE: FourCharCode = fourcc!(b"gain");
/// ```
#[macro_export]
macro_rules! fourcc {
    ($s:literal) => {{
        const BYTES: &[u8] = $s;
        const _: () = assert!(BYTES.len() == 4, "FourCC must be exactly 4 bytes");
        const _: () = assert!(BYTES[0].is_ascii(), "FourCC byte 0 must be ASCII");
        const _: () = assert!(BYTES[1].is_ascii(), "FourCC byte 1 must be ASCII");
        const _: () = assert!(BYTES[2].is_ascii(), "FourCC byte 2 must be ASCII");
        const _: () = assert!(BYTES[3].is_ascii(), "FourCC byte 3 must be ASCII");
        $crate::config::FourCharCode::new(&[BYTES[0], BYTES[1], BYTES[2], BYTES[3]])
    }};
}

// =========================================================================
// Subcategory
// =========================================================================

/// Plugin subcategory for more specific classification.
///
/// These map directly to VST3 subcategories and AU tags.
/// Use with `Config::with_subcategories()` to specify plugin characteristics.
///
/// # Example
///
/// ```ignore
/// pub static CONFIG: Config = Config::new("My Compressor", Category::Effect, "Mfgr", "comp")
///     .with_subcategories(&[Subcategory::Dynamics]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subcategory {
    // === Effect Subcategories ===
    /// Scope, FFT-Display, Loudness Processing
    Analyzer,
    /// Tools dedicated to Bass Guitar
    Bass,
    /// Channel strip tools
    ChannelStrip,
    /// Delay, Multi-tap Delay, Ping-Pong Delay
    Delay,
    /// Amp Simulator, Sub-Harmonic, SoftClipper
    Distortion,
    /// Tools dedicated to Drums
    Drums,
    /// Compressor, Expander, Gate, Limiter, Maximizer
    Dynamics,
    /// Equalization, Graphical EQ
    Eq,
    /// WahWah, ToneBooster, Specific Filter
    Filter,
    /// Tone Generator, Noise Generator
    Generator,
    /// Tools dedicated to Guitar
    Guitar,
    /// Dither, Noise Shaping
    Mastering,
    /// Tools dedicated to Microphone
    Microphone,
    /// Phaser, Flanger, Chorus, Tremolo, Vibrato, AutoPan
    Modulation,
    /// Network-based effects
    Network,
    /// Pitch Processing, Pitch Correction, Vocal Tuning
    PitchShift,
    /// Denoiser, Declicker
    Restoration,
    /// Reverberation, Room Simulation, Convolution Reverb
    Reverb,
    /// MonoToStereo, StereoEnhancer
    Spatial,
    /// LFE Splitter, Bass Manager
    Surround,
    /// Volume, Mixer, Tuner
    Tools,
    /// Tools dedicated to Vocals
    Vocals,

    // === Instrument Subcategories ===
    /// Instrument for Drum sounds
    Drum,
    /// External wrapped hardware
    External,
    /// Instrument for Piano sounds
    Piano,
    /// Instrument based on Samples
    Sampler,
    /// Instrument based on Synthesis
    Synth,

    // === Channel Configuration ===
    /// Mono only plug-in
    Mono,
    /// Stereo only plug-in
    Stereo,
    /// Ambisonics channel
    Ambisonics,
    /// Mixconverter, Up-Mixer, Down-Mixer
    UpDownMix,

    // === Processing Constraints ===
    /// Supports only realtime processing
    OnlyRealTime,
    /// Offline processing only
    OnlyOfflineProcess,
    /// Works as normal insert plug-in only (no offline)
    NoOfflineProcess,
}

impl Subcategory {
    /// Get the VST3 subcategory string.
    pub const fn to_vst3(&self) -> &'static str {
        match self {
            // Effect subcategories
            Subcategory::Analyzer => "Analyzer",
            Subcategory::Bass => "Bass",
            Subcategory::ChannelStrip => "Channel Strip",
            Subcategory::Delay => "Delay",
            Subcategory::Distortion => "Distortion",
            Subcategory::Drums => "Drums",
            Subcategory::Dynamics => "Dynamics",
            Subcategory::Eq => "EQ",
            Subcategory::Filter => "Filter",
            Subcategory::Generator => "Generator",
            Subcategory::Guitar => "Guitar",
            Subcategory::Mastering => "Mastering",
            Subcategory::Microphone => "Microphone",
            Subcategory::Modulation => "Modulation",
            Subcategory::Network => "Network",
            Subcategory::PitchShift => "Pitch Shift",
            Subcategory::Restoration => "Restoration",
            Subcategory::Reverb => "Reverb",
            Subcategory::Spatial => "Spatial",
            Subcategory::Surround => "Surround",
            Subcategory::Tools => "Tools",
            Subcategory::Vocals => "Vocals",
            // Instrument subcategories
            Subcategory::Drum => "Drum",
            Subcategory::External => "External",
            Subcategory::Piano => "Piano",
            Subcategory::Sampler => "Sampler",
            Subcategory::Synth => "Synth",
            // Channel configuration
            Subcategory::Mono => "Mono",
            Subcategory::Stereo => "Stereo",
            Subcategory::Ambisonics => "Ambisonics",
            Subcategory::UpDownMix => "Up-Downmix",
            // Processing constraints
            Subcategory::OnlyRealTime => "OnlyRT",
            Subcategory::OnlyOfflineProcess => "OnlyOfflineProcess",
            Subcategory::NoOfflineProcess => "NoOfflineProcess",
        }
    }

    /// Get the AU tag string.
    ///
    /// AU tags are simpler and don't have all VST3 distinctions.
    /// Returns `None` for subcategories that don't map to AU tags. An Audio
    /// Unit has its tags in the Info.plist of its bundle, where xtask writes
    /// them after the tag of the component type.
    pub const fn to_au_tag(&self) -> Option<&'static str> {
        match self {
            Subcategory::Analyzer => Some("Analyzer"),
            Subcategory::Delay => Some("Delay"),
            Subcategory::Distortion => Some("Distortion"),
            Subcategory::Dynamics => Some("Dynamics"),
            Subcategory::Eq => Some("EQ"),
            Subcategory::Filter => Some("Filter"),
            Subcategory::Mastering => Some("Mastering"),
            Subcategory::Modulation => Some("Modulation"),
            Subcategory::PitchShift => Some("Pitch Shift"),
            Subcategory::Restoration => Some("Restoration"),
            Subcategory::Reverb => Some("Reverb"),
            Subcategory::Drum => Some("Drums"),
            Subcategory::Sampler => Some("Sampler"),
            Subcategory::Synth => Some("Synth"),
            Subcategory::Piano => Some("Piano"),
            Subcategory::Generator => Some("Generator"),
            // These don't have direct AU tag equivalents
            _ => None,
        }
    }
}

/// Plugin type - determines how hosts categorize and use the plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// Audio effect (EQ, compressor, reverb, delay)
    Effect,
    /// Virtual instrument (synth, sampler, drum machine)
    Instrument,
    /// MIDI processor (arpeggiator, chord generator)
    MidiEffect,
    /// Audio generator (test tones, noise, file player)
    Generator,
}

impl Category {
    /// Convert to VST3 base category string.
    ///
    /// VST3 has no MIDI effects. A MIDI effect is an effect that may be
    /// loaded as an instrument too (`Fx|Instrument`): Cubase and Studio One
    /// take no MIDI insert from another vendor, so there it goes on an
    /// instrument track of its own, whose MIDI output another track takes
    /// as its input.
    pub const fn to_vst3_category(&self) -> &'static str {
        match self {
            Category::Effect => "Fx",
            Category::MidiEffect => "Fx|Instrument",
            Category::Instrument => "Instrument",
            Category::Generator => "Generator",
        }
    }
}

/// The MIDI protocol an Audio Unit asks the host to send its MIDI input in
/// (see [`Config::midi_protocol`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MidiProtocol {
    /// MIDI 1.0: 7-bit values, RPN and NRPN as control change sequences.
    #[default]
    Midi1,
    /// MIDI 2.0: 16-bit velocity, 32-bit controllers, per-note controllers
    /// and pitch bend, note attributes.
    Midi2,
}

/// Default SysEx bytes one block holds in each direction.
pub const DEFAULT_SYSEX_BYTES_PER_BLOCK: usize = 16 * 1024;

/// Unified plugin configuration.
///
/// Contains all plugin metadata: shared fields (name, vendor, category),
/// plugin identity (AU four-char codes) and format-specific settings
/// (VST3 component UIDs). The VST3 component UID is derived automatically
/// from the AU codes via FNV-1a hash unless explicitly overridden.
///
/// # Example
///
/// ```ignore
/// use beamer_core::{Config, config::Category};
///
/// pub static CONFIG: Config = Config::new("My Plugin", Category::Effect, "Mfgr", "plgn")
///     .with_vendor("My Company")
///     .with_version(env!("CARGO_PKG_VERSION"));
/// ```
#[derive(Debug, Clone)]
pub struct Config {
    /// Plugin name displayed in the DAW.
    pub name: &'static str,

    /// Plugin category (effect, instrument, etc.)
    pub category: Category,

    /// Vendor/company name.
    pub vendor: &'static str,

    /// Vendor URL.
    pub url: &'static str,

    /// Vendor email.
    pub email: &'static str,

    /// Plugin version string.
    pub version: &'static str,

    /// Plugin subcategories for more specific classification.
    pub subcategories: &'static [Subcategory],

    /// Whether the plugin receives MIDI (AU and VST3). On by default for
    /// instruments and MIDI effects. An effect with MIDI input is a music
    /// effect in AU (see [`au_component_type`](Self::au_component_type)).
    pub midi_input: bool,

    /// Whether the plugin sends MIDI (AU and VST3). On by default for MIDI
    /// effects.
    pub midi_output: bool,

    /// The MIDI protocol an Audio Unit with MIDI input asks the host for,
    /// MIDI 1.0 by default. The host then sends its MIDI as event lists of
    /// Universal MIDI Packets in that protocol, translating what it has. A
    /// plugin gets the same events either way; MIDI 2.0 adds resolution
    /// and per-note messages. VST3 hosts send the same events whatever
    /// this says.
    pub midi_protocol: MidiProtocol,

    /// Manufacturer code (4-character identifier for your company/brand).
    pub manufacturer: FourCharCode,

    /// Subtype code (4-character identifier for this specific plugin).
    pub subtype: FourCharCode,

    /// Explicit VST3 component UID override. When `None`, the UID is
    /// derived from the manufacturer and subtype codes via FNV-1a hash.
    pub vst3_id: Option<[u32; 4]>,

    /// Explicit VST3 controller UID. When `None`, the plugin uses the
    /// combined component pattern (processor + controller in one object).
    pub vst3_controller_id: Option<[u32; 4]>,

    /// SysEx bytes one block (one process or render call) holds in each
    /// direction, counting the F0 and F7 of each message. It sizes the pool
    /// of the MIDI input and that of the MIDI output; a message that does
    /// not fit in what is left of it is dropped, never cut.
    pub sysex_bytes_per_block: usize,

    /// Apply host automation at the sample it is meant for, by running a
    /// host block as sub-blocks that start at the parameter changes (AU
    /// and VST3). Without it every change of a block is applied before one
    /// `process()` call for the whole block.
    pub sample_accurate_automation: bool,

    /// The name of MIDI note 60 in the plugin's note names (`kind =
    /// "note_number"`), [`MiddleC::C3`](crate::MiddleC::C3) by default. The
    /// format wrappers hand it to the model's parameters when they create it
    /// and to the web UI as `__BEAMER__.middleC`.
    pub middle_c: crate::MiddleC,

    /// How much the plugin logs, or nothing for no logger (see
    /// [`logging`](crate::logging)).
    pub log_level: Option<crate::logging::LogLevel>,

    /// The subsystem the messages are logged under: the plugin's bundle
    /// identifier.
    pub log_subsystem: &'static str,

    /// The web UI's files, embedded in the binary. Set by the proc macro
    /// from the `webview` directory. These or a
    /// [`webview_url`](Self::webview_url) give the plugin an editor.
    pub webview_assets: Option<&'static crate::EmbeddedAssets>,

    /// Dev server URL of the web UI. Takes priority over
    /// [`webview_assets`](Self::webview_assets) when set.
    pub webview_url: Option<&'static str>,

    /// Initial editor width in pixels.
    pub editor_width: u32,

    /// Initial editor height in pixels.
    pub editor_height: u32,

    /// Background color (RGBA, 0-255) painted on the parent view's layer
    /// before the WKWebView loads. Prevents the host's default white from
    /// flashing while web content renders.
    /// All-zero means no override (platform default).
    pub editor_background_color: [u8; 4],
}

/// Helper to convert a string literal to a 4-byte array at compile time.
const fn str_to_four_bytes(s: &str) -> [u8; 4] {
    let bytes = s.as_bytes();
    assert!(bytes.len() == 4, "FourCC string must be exactly 4 bytes");
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

// =========================================================================
// VST3 UUID derivation (FNV-1a 128-bit)
// =========================================================================

/// Beamer namespace salt for VST3 UID derivation.
const BEAMER_VST3_NAMESPACE: &[u8; 15] = b"beamer-vst3-uid";

/// Derive VST3 UID parts from a namespace and FourCC codes.
const fn derive_vst3_uid(namespace: &[u8], manufacturer: &[u8; 4], subtype: &[u8; 4]) -> [u32; 4] {
    // Build input: namespace + manufacturer + subtype
    // Use a fixed-size buffer large enough for any namespace we use (max 16 bytes + 8)
    let ns_len = namespace.len();
    let total_len = ns_len + 8;
    let mut data = [0u8; 24]; // max size
    let mut i = 0;
    while i < ns_len {
        data[i] = namespace[i];
        i += 1;
    }
    data[ns_len] = manufacturer[0];
    data[ns_len + 1] = manufacturer[1];
    data[ns_len + 2] = manufacturer[2];
    data[ns_len + 3] = manufacturer[3];
    data[ns_len + 4] = subtype[0];
    data[ns_len + 5] = subtype[1];
    data[ns_len + 6] = subtype[2];
    data[ns_len + 7] = subtype[3];

    // Hash only the relevant bytes
    let hash = fnv1a_128_len(&data, total_len);
    [
        (hash >> 96) as u32,
        (hash >> 64) as u32,
        (hash >> 32) as u32,
        hash as u32,
    ]
}

/// FNV-1a 128-bit hash with explicit length (for fixed-size buffer usage in const fn).
const fn fnv1a_128_len(data: &[u8], len: usize) -> u128 {
    const OFFSET: u128 = 0x6c62272e07bb0142_62b821756295c58d;
    const PRIME: u128 = 0x0000000001000000_000000000000013B;
    let mut hash = OFFSET;
    let mut i = 0;
    while i < len {
        hash ^= data[i] as u128;
        hash = hash.wrapping_mul(PRIME);
        i += 1;
    }
    hash
}

// =========================================================================
// UUID string parsing (compile-time)
// =========================================================================

/// Parse a hex character to its numeric value.
const fn hex_to_u8(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'A'..=b'F' => c - b'A' + 10,
        b'a'..=b'f' => c - b'a' + 10,
        _ => panic!("Invalid hex character in UUID"),
    }
}

/// Parse 8 hex digits (skipping dashes) into a u32.
const fn parse_uuid_u32(bytes: &[u8], start: usize) -> u32 {
    let mut result: u32 = 0;
    let mut i = 0;
    let mut hex_count = 0;
    while hex_count < 8 {
        let c = bytes[start + i];
        if c != b'-' {
            result = (result << 4) | (hex_to_u8(c) as u32);
            hex_count += 1;
        }
        i += 1;
    }
    result
}

/// Parse a UUID string ("XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX") into [u32; 4].
const fn parse_uuid(uuid: &str) -> [u32; 4] {
    let bytes = uuid.as_bytes();
    assert!(
        bytes.len() == 36,
        "vst3_id must be a UUID in format XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"
    );
    [
        parse_uuid_u32(bytes, 0),
        parse_uuid_u32(bytes, 9),
        parse_uuid_u32(bytes, 19),
        parse_uuid_u32(bytes, 28),
    ]
}

impl Config {
    /// Create a new plugin configuration.
    ///
    /// # Arguments
    ///
    /// * `name` - Plugin name displayed in the DAW
    /// * `category` - Plugin category (effect, instrument, etc.)
    /// * `manufacturer_code` - 4-character manufacturer code (e.g., "Bmer")
    /// * `plugin_code` - 4-character plugin code (e.g., "gain")
    ///
    /// # Panics
    /// Panics at compile time if manufacturer_code or plugin_code are not exactly 4 ASCII characters.
    ///
    /// # Example
    ///
    /// ```ignore
    /// pub static CONFIG: Config = Config::new("My Plugin", Category::Effect, "Mfgr", "plgn")
    ///     .with_vendor("My Company")
    ///     .with_version(env!("CARGO_PKG_VERSION"));
    /// ```
    pub const fn new(name: &'static str, category: Category, manufacturer_code: &str, plugin_code: &str) -> Self {
        Self {
            name,
            category,
            vendor: "Unknown Vendor",
            url: "",
            email: "",
            version: "1.0.0",
            subcategories: &[],
            // Instruments and MIDI effects receive MIDI, MIDI effects send it.
            midi_input: matches!(category, Category::Instrument | Category::MidiEffect),
            midi_output: matches!(category, Category::MidiEffect),
            midi_protocol: MidiProtocol::Midi1,
            manufacturer: FourCharCode::new(&str_to_four_bytes(manufacturer_code)),
            subtype: FourCharCode::new(&str_to_four_bytes(plugin_code)),
            vst3_id: None,
            vst3_controller_id: None,
            sysex_bytes_per_block: DEFAULT_SYSEX_BYTES_PER_BLOCK,
            sample_accurate_automation: false,
            middle_c: crate::MiddleC::C3,
            log_level: None,
            log_subsystem: "",
            webview_assets: None,
            webview_url: None,
            editor_width: 0,
            editor_height: 0,
            editor_background_color: [0; 4],
        }
    }

    /// Set the vendor name.
    #[doc(hidden)]
    pub const fn with_vendor(mut self, vendor: &'static str) -> Self {
        self.vendor = vendor;
        self
    }

    /// Set the vendor URL.
    #[doc(hidden)]
    pub const fn with_url(mut self, url: &'static str) -> Self {
        self.url = url;
        self
    }

    /// Set the vendor email.
    #[doc(hidden)]
    pub const fn with_email(mut self, email: &'static str) -> Self {
        self.email = email;
        self
    }

    /// Set the version string.
    #[doc(hidden)]
    pub const fn with_version(mut self, version: &'static str) -> Self {
        self.version = version;
        self
    }

    /// Set the web UI's embedded files, which gives the plugin an editor.
    #[doc(hidden)]
    pub const fn with_webview_assets(mut self, assets: &'static crate::EmbeddedAssets) -> Self {
        self.webview_assets = Some(assets);
        self
    }

    /// Set the dev server URL of the web UI, which gives the plugin an
    /// editor.
    #[doc(hidden)]
    pub const fn with_webview_url(mut self, url: &'static str) -> Self {
        self.webview_url = Some(url);
        self
    }

    /// Set the initial editor size in pixels.
    #[doc(hidden)]
    pub const fn with_editor_size(mut self, width: u32, height: u32) -> Self {
        self.editor_width = width;
        self.editor_height = height;
        self
    }

    /// Set the background color painted on the parent view while web content
    /// loads. Specified as `[R, G, B, A]` with each component in 0-255 range.
    #[doc(hidden)]
    pub const fn with_editor_background_color(mut self, rgba: [u8; 4]) -> Self {
        self.editor_background_color = rgba;
        self
    }

    /// Set the plugin subcategories.
    ///
    /// Subcategories provide more specific classification beyond the main category.
    /// They are used for VST3 subcategory strings and AU tags.
    #[doc(hidden)]
    pub const fn with_subcategories(mut self, subcategories: &'static [Subcategory]) -> Self {
        self.subcategories = subcategories;
        self
    }

    /// Override the auto-derived VST3 component UID with an explicit UUID.
    ///
    /// By default, the VST3 UID is derived from the manufacturer and subtype
    /// codes. Use this only when you need a specific UUID (e.g., matching an
    /// existing shipped plugin).
    ///
    /// # Arguments
    ///
    /// * `uuid` - UUID string in format "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"
    #[doc(hidden)]
    pub const fn with_vst3_id(mut self, uuid: &'static str) -> Self {
        self.vst3_id = Some(parse_uuid(uuid));
        self
    }

    /// Set an explicit VST3 controller UID to enable split component/controller mode.
    ///
    /// By default, plugins use the combined component pattern (processor and
    /// controller in one object). Use this for split architecture.
    ///
    /// # Arguments
    ///
    /// * `uuid` - UUID string in format "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"
    #[doc(hidden)]
    pub const fn with_vst3_controller_id(mut self, uuid: &'static str) -> Self {
        self.vst3_controller_id = Some(parse_uuid(uuid));
        self
    }

    /// Set the SysEx bytes one block holds in each direction (see
    /// [`sysex_bytes_per_block`](Self::sysex_bytes_per_block)). Default is
    /// 16 KiB.
    #[doc(hidden)]
    pub const fn with_sysex_bytes_per_block(mut self, bytes: usize) -> Self {
        self.sysex_bytes_per_block = bytes;
        self
    }

    /// Set whether the plugin receives MIDI (see
    /// [`midi_input`](Self::midi_input)). `#[beamer::export]` sets it from
    /// `midi.input` in `Config.toml`.
    ///
    /// # Panics
    ///
    /// Panics when a MIDI effect turns MIDI input off or a generator turns
    /// it on, at compile time for a `static`. A generator that plays MIDI
    /// is an instrument.
    pub const fn with_midi_input(mut self, enabled: bool) -> Self {
        match self.category {
            Category::MidiEffect => assert!(enabled, "a MIDI effect needs MIDI input"),
            Category::Generator => {
                assert!(!enabled, "a generator has no MIDI input, use the instrument category")
            }
            Category::Effect | Category::Instrument => {}
        }
        self.midi_input = enabled;
        self
    }

    /// Set whether the plugin sends MIDI (see
    /// [`midi_output`](Self::midi_output)). `#[beamer::export]` sets it from
    /// `midi.output` in `Config.toml`.
    pub const fn with_midi_output(mut self, enabled: bool) -> Self {
        self.midi_output = enabled;
        self
    }

    /// Set the MIDI protocol an Audio Unit asks the host for (see
    /// [`midi_protocol`](Self::midi_protocol)). `#[beamer::export]` sets it
    /// from `midi.protocol` in `Config.toml`.
    ///
    /// # Panics
    ///
    /// Panics for MIDI 2.0 without MIDI input, at compile time for a
    /// `static`. Set MIDI input first.
    pub const fn with_midi_protocol(mut self, protocol: MidiProtocol) -> Self {
        assert!(
            self.midi_input || matches!(protocol, MidiProtocol::Midi1),
            "midi_protocol needs MIDI input"
        );
        self.midi_protocol = protocol;
        self
    }

    /// Apply host automation sample-accurately (see
    /// [`sample_accurate_automation`](Self::sample_accurate_automation)).
    /// `#[beamer::export]` sets it from `sample_accurate_automation` in
    /// `Config.toml`.
    pub const fn with_sample_accurate_automation(mut self) -> Self {
        self.sample_accurate_automation = true;
        self
    }

    /// Name MIDI note 60 `middle_c` in note names (see
    /// [`middle_c`](Self::middle_c)). `#[beamer::export]` sets it from
    /// `midi.middle_c` in `Config.toml`.
    pub const fn with_middle_c(mut self, middle_c: crate::MiddleC) -> Self {
        self.middle_c = middle_c;
        self
    }

    /// Log the framework's and the plugin's messages up to `level` to the
    /// system log, under `subsystem` (see [`logging`](crate::logging)).
    ///
    /// Without this the plugin installs no logger. `#[beamer::export]`
    /// sets it from `log_level` in `Config.toml`, with the plugin's bundle
    /// identifier as the subsystem (`com.<vendor>.<package>` or the
    /// `bundle_id` in `Config.toml`).
    pub const fn with_logging(
        mut self,
        level: crate::logging::LogLevel,
        subsystem: &'static str,
    ) -> Self {
        self.log_level = Some(level);
        self.log_subsystem = subsystem;
        self
    }

    /// The subsystem of the plugin's messages in the system log, for a
    /// plugin that logs without a level of its own: a diagnostics build or
    /// one with the allocation check. `#[beamer::export]` sets it to the
    /// plugin's bundle identifier.
    pub const fn with_log_subsystem(mut self, subsystem: &'static str) -> Self {
        self.log_subsystem = subsystem;
        self
    }

    /// Whether the plugin has an editor: a web UI, embedded or from a dev
    /// server.
    pub const fn has_editor(&self) -> bool {
        self.webview_assets.is_some() || self.webview_url.is_some()
    }

    /// Get VST3 component UID as [u32; 4].
    ///
    /// Returns the explicit override if set via `with_vst3_id()`, otherwise
    /// derives a UID from the manufacturer and subtype codes via FNV-1a hash.
    pub const fn vst3_uid_parts(&self) -> [u32; 4] {
        match self.vst3_id {
            Some(parts) => parts,
            None => derive_vst3_uid(
                BEAMER_VST3_NAMESPACE.as_slice(),
                self.manufacturer.as_bytes(),
                self.subtype.as_bytes(),
            ),
        }
    }

    /// Get VST3 controller UID as [u32; 4], if split component/controller mode is enabled.
    pub const fn vst3_controller_uid_parts(&self) -> Option<[u32; 4]> {
        self.vst3_controller_id
    }

    /// The AU component type code (FourCC as u32, big-endian).
    ///
    /// Follows the category, except that an effect with MIDI input is a
    /// music effect (`aumf`): hosts send MIDI only to the component types
    /// that take it.
    pub const fn au_component_type(&self) -> u32 {
        let code = match self.category {
            Category::Effect if self.midi_input => b"aumf",
            Category::Effect => b"aufx",
            Category::Instrument => b"aumu",
            Category::MidiEffect => b"aumi",
            Category::Generator => b"augn",
        };
        u32::from_be_bytes(*code)
    }

    /// Get the manufacturer code as a u32.
    pub const fn manufacturer_u32(&self) -> u32 {
        self.manufacturer.as_u32()
    }

    /// Get the subtype code as a u32.
    pub const fn subtype_u32(&self) -> u32 {
        self.subtype.as_u32()
    }

    /// Build the VST3 subcategories string.
    ///
    /// Combines the main category with subcategories using pipe separators.
    /// For example: `Category::Effect` with `[Subcategory::Dynamics]` becomes `"Fx|Dynamics"`.
    pub fn vst3_subcategories(&self) -> String {
        let mut result = String::from(self.category.to_vst3_category());
        for sub in self.subcategories {
            result.push('|');
            result.push_str(sub.to_vst3());
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vst3_subcategories_of_each_category() {
        let effect = Config::new("Effect", Category::Effect, "Test", "efct");
        assert_eq!(effect.vst3_subcategories(), "Fx");

        // A MIDI effect can be loaded as an instrument too.
        let midi_effect = Config::new("Midi", Category::MidiEffect, "Test", "midi");
        assert_eq!(midi_effect.vst3_subcategories(), "Fx|Instrument");
        let tools = midi_effect.with_subcategories(&[Subcategory::Tools]);
        assert_eq!(tools.vst3_subcategories(), "Fx|Instrument|Tools");

        let instrument = Config::new("Synth", Category::Instrument, "Test", "synt")
            .with_subcategories(&[Subcategory::Synth]);
        assert_eq!(instrument.vst3_subcategories(), "Instrument|Synth");
    }
}
