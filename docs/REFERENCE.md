# Beamer API Reference

**Version:** 0.2.4

This document provides detailed API documentation for Beamer. For high-level architecture and design decisions, see [ARCHITECTURE.md](../ARCHITECTURE.md). For building, installing and testing plugins, see [BUILDING.md](BUILDING.md). For the WebView editor, see [WEBVIEW.md](WEBVIEW.md).

---

## Table of Contents

1. [Core API](#core-api)
2. [MIDI Reference](#midi-reference)
3. [Format Notes](#format-notes)

---

## Core API

### Plugin Configuration

Every plugin requires a `Config.toml` file in the crate root (next to `Cargo.toml`) containing format-agnostic metadata. This configuration is read at compile time by the `#[beamer::export]` macro and applies to all plugin formats (AU and VST3). A key that is not one of the keys below is a build error, so a misspelled key cannot leave its setting at the default unnoticed.

The keys at the top level describe the plugin. The settings of a part of it each have a table: `[editor]`, `[midi]`, `[app]` and `[vst3]`. TOML reads every key after a table's header as part of that table, so the top-level keys come first. A top-level key written after a table is a build error that says where the key belongs. This reference names a key in a table by its path, such as `editor.size`. TOML reads `editor.size = [600, 400]` as `size` in the `[editor]` table, so a file may use either form.

**Config.toml:**

```toml
name = "My Plugin"
category = "effect"
subcategories = ["dynamics"]
manufacturer_code = "Myco"
plugin_code = "mypg"
vendor = "My Company"
bundle_id = "com.mycompany.my-plugin"
url = "https://example.com"
email = "support@example.com"
log_level = "warn"

# For a plugin with a web UI.
[editor]
size = [600, 400]
background_color = "#1a1a2e"
```

**Required keys:**

| Key | Type | Description |
|-----|------|-------------|
| `name` | String | Plugin name displayed in DAW, also the file name of its bundles |
| `category` | String | Plugin type: `"effect"`, `"instrument"`, `"midi_effect"` or `"generator"` |
| `manufacturer_code` | String | 4-character manufacturer code (e.g., `"Myco"`) |
| `plugin_code` | String | 4-character plugin code (e.g., `"mypg"`) |

**Optional keys at the top level:**

| Key | Type | Description |
|-----|------|-------------|
| `vendor` | String | Company/developer name. Required without a `bundle_id` |
| `bundle_id` | String | The bundle identifier, by which macOS and iOS know the plugin: two or more parts with a dot between them, each of ASCII letters, digits and hyphens. The formats add a part of their own (`.audiounit`, `.component`). Default: `com.<vendor>.<package>`, with the letters and digits of the vendor in lowercase ("My Company" gives `com.mycompany.my-plugin`) |
| `url` | String | Vendor website |
| `email` | String | Support email |
| `subcategories` | Array | Subcategory strings for DAW browser organization (e.g., `["dynamics", "eq"]`) |
| `sample_accurate_automation` | Boolean | Apply host parameter changes within a block instead of before it, by running a block as sub-blocks (default: `false`, see [Sample-Accurate Automation](#sample-accurate-automation)) |
| `log_level` | String | Log the framework's and the plugin's messages up to this level: `"error"`, `"warn"`, `"info"`, `"debug"` or `"trace"` (see [Logging](#logging)). Without it the plugin installs no logger |

**`[editor]`:** the editor of a plugin with a web UI (see [WEBVIEW.md](WEBVIEW.md#configuration)).

| Key | Type | Description |
|-----|------|-------------|
| `size` | Array | Initial editor size as `[width, height]` in pixels, both above 0; a VST3 host cannot make the editor smaller. Required for a plugin with a web UI, which the macro finds in `webview/` or at `BEAMER_DEV_URL` (see [WEBVIEW.md](WEBVIEW.md#asset-embedding)); checked but not used without one |
| `background_color` | String | Hex color (e.g. `"#1a1a2e"`) painted on the parent view behind the WebView while content loads |

**`[midi]`:** the plugin's MIDI and the names of notes (see [MIDI Reference](#midi-reference)).

| Key | Type | Description |
|-----|------|-------------|
| `input` | Boolean | Whether the plugin receives MIDI (default: `true` for instruments and MIDI effects, `false` otherwise). An effect with MIDI input is a music effect in AU (see [AU Component Types](#au-component-types)). A MIDI effect always has MIDI input, a generator never |
| `output` | Boolean | Whether the plugin sends MIDI (default: `true` for MIDI effects, `false` otherwise) |
| `protocol` | String | The MIDI protocol an Audio Unit with MIDI input asks the host for: `"1.0"` (default) or `"2.0"` (see [MIDI Input](#midi-input)). Needs MIDI input |
| `sysex_bytes_per_block` | Integer | SysEx bytes one block (one process or render call) holds in each direction, counting the F0 and F7 of each message (default: 16384, see [SysEx Handling](#sysex-handling)) |
| `middle_c` | String | The name of MIDI note 60 in note names (`kind = "note_number"` and `noteName()` in the web UI): `"C3"` (default, as in Logic, Cubase, Pro Tools, Ableton Live, Bitwig and Studio One) or `"C4"` (as in Reaper and scientific pitch notation). Needs no MIDI input: a tuner names the notes it hears with it |

**`[app]`:** the plugin's own app (see [BUILDING.md](BUILDING.md#the-app-on-ios)).

| Key | Type | Description |
|-----|------|-------------|
| `microphone_usage` | String | Why the app asks for the microphone, as the system shows it in its question. Only for an effect. Without it the app says `<name> uses the microphone as its audio input.` |
| `audio_output` | Boolean | Whether the plugin is heard in its own app (default: `true` for a plugin without an audio input, `false` for an effect, where a microphone next to a speaker feeds back). Off, the plugin still runs, so a tuner or an analyzer shows its input. Not for a MIDI effect, which has no audio |
| `keeps_screen_on` | Boolean | Whether the screen stays on while the app shows (default: `false`) |

**`[vst3]`:** the plugin's IDs for VST3 hosts: a component ID in place of the one derived from the codes (see [Component ID](#component-id)) and a controller ID for a split component and controller.

| Key | Type | Description |
|-----|------|-------------|
| `id` | String | Override auto-derived VST3 UUID (format: `"XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"`) |
| `controller_id` | String | VST3 controller UUID for split component/controller architecture (format: `"XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"`) |

**Notes:**

- Version is automatically read from `CARGO_PKG_VERSION`
- VST3 UUID is auto-derived from `manufacturer_code` and `plugin_code` unless `vst3.id` is specified
- The 4-character codes are used for both AU FourCC identifiers and VST3 UUID derivation
- `category` (and `midi.input` for an effect) determines the AU component type (see [AU Component Types](#au-component-types))
- By convention the top-level keys are ordered as in the example above: first identity (`name`, `category`, `subcategories`), then codes (`manufacturer_code`, `plugin_code`), then metadata (`vendor`, `bundle_id`, `url`, `email`) and finally settings (`sample_accurate_automation`, `log_level`). The tables follow in the order of this section

#### Logging

The framework reports problems through the `log` crate: entries of a saved state it had to skip, MIDI or parameter events the audio thread had to drop, a WebView that could not load. A plugin sees these (and its own `log` messages) once it sets `log_level` in `Config.toml`. The wrappers then install a logger when the plugin is loaded.

On macOS and iOS the messages go to the unified system log, under the bundle identifier (`com.<vendor>.<package>` unless `bundle_id` is set) as the subsystem and a category per format (`vst3`, `au`). A plugin's own app on iOS adds its messages under the category `app` (see [The app on iOS](BUILDING.md#the-app-on-ios) for reading the log of a simulator). This works in every host, also in the sandboxed process of an AUv3. Read them as they come with:

```bash
cargo xtask log <package>
```

or later with `cargo xtask log <package> --last 1h` (or `/usr/bin/log show --last 1h --info --predicate 'subsystem == "com.mycompany.my-plugin"'`, with the full path because `log` is a different command in the zsh shell), or in Console.app. Warnings and errors stay in the system log, debug messages only show up while you watch. Other platforms do not log yet. `cargo xtask log` reads the log of the Mac it runs on.

Every plugin binary has its own logger, so a plugin cannot get in the way of the host or of other plugins. A plugin that installs a logger of its own does not set `log_level`. Nothing logs on the audio thread: the wrappers note dropped events there and log them later on a host thread. A plugin's `process()` should not log either. The one exception is the report of the [allocation check](#allocation-check) in debug builds.

A diagnostics build (`cargo xtask bundle <package> <formats> --diagnostics`) installs the logger at level `info` or above, also without `log_level`. It logs what the host does with the plugin under the target `diagnostics`. See [Testing in a DAW](BUILDING.md#in-a-daw).

### Two-Struct Pattern

A Beamer plugin is two structs: the **Model** that every thread shares and the **Processor** that the audio thread owns.

| Struct | Marked with | Purpose |
|--------|-------------|---------|
| `*Model` | `#[beamer::model]`, `impl Model` | The parameters, `State` fields and everything else the threads share. Describes the plugin to the host and creates the processor, for as long as the plugin instance lives |
| `*Processor` | `impl Processor` | DSP logic and state, created by `prepare()`, shares the model |

A nested group of parameters is a struct marked with `#[beamer::group]` (see [Nested Parameter Groups](#nested-parameter-groups)).

**Lifecycle:**

```
Model (in one Arc, lives as long as the instance)
   ▲                 │
   │                 ▼ prepare(self: Arc<Self>, setup)
   │                 │
   └─────shares── Processor (ready for audio)
                     │
                     ▼ dropped when the host releases the audio
                       resources or changes the setup
                 (the model creates the next one)
```

**Minimal Example:**

```rust
use beamer::prelude::*;

// 1. Model - what every thread shares, describes the plugin to the host.
#[beamer::export]
#[beamer::model]
pub struct GainModel {
    #[parameter(id = "gain", name = "Gain", default = 0.0, range = -60.0..=12.0, kind = "db")]
    pub gain: FloatParameter,
}

impl Model for GainModel {
    // A plain gain needs no setup. Use SampleRate for delays and
    // MaxBufferSize for FFT.
    type Setup = ();
    type Processor = GainProcessor;
    fn prepare(self: Arc<Self>, _: ()) -> GainProcessor {
        GainProcessor { model: self }
    }
}

// 2. Processor - owned by the audio thread, shares the model.
pub struct GainProcessor {
    model: Arc<GainModel>,
}

impl Processor for GainProcessor {
    fn process(&mut self, buffer: &mut Buffer, _: &mut AuxiliaryBuffers, _: &ProcessContext) {
        let gain = self.model.gain.as_linear() as f32;
        for channel in buffer.channels_mut() {
            for sample in channel {
                *sample *= gain;
            }
        }
    }
}
```

**Plugin Export:**

The `#[beamer::export]` macro on the model struct reads `Config.toml` from the crate root at compile time and generates:
- `pub static CONFIG: Config` from the TOML configuration
- Format-specific plugin entry points for AU and VST3
- For a plugin with a `webview/package.json`, a test that compares the page's `webview/src/model-types.ts` with the model (see [Model Types](WEBVIEW.md#model-types))

`#[beamer::export]` and `#[beamer::model]` can be written in either order.

See [Plugin Configuration](#plugin-configuration) for the Config.toml format and [Factory Presets](#factory-presets) for presets.

The following sections cover [Parameters](#parameters), the [Model trait](#model-trait) and the [Processor trait](#processor-trait).

### Parameters

Declare the parameters as fields of the model with declarative attributes. `#[beamer::model]` generates all required trait implementations automatically.

**Features:**
- Declarative parameter definitions with compile-time validation
- Automatic state serialization/deserialization
- Parameter smoothing to avoid zipper noise during automation

#### The Model Attribute

The attribute generates everything, including `Default`:

```rust
use beamer::prelude::*;

#[beamer::model]
pub struct GainModel {
    #[parameter(id = "gain", name = "Gain", default = 0.0, range = -60.0..=12.0, kind = "db")]
    pub gain: FloatParameter,

    #[parameter(id = "bypass", bypass)]
    pub bypass: BoolParameter,
}

// No manual new() or Default impl needed - the attribute generates everything!
```

`#[beamer::model]` (and `#[beamer::group]` for a nested group) generates:
- `Parameters` trait implementation (count, iter, by_id, groups, smoothing), which also makes the struct a `ParameterStore` for the host
- `Saved` trait implementation (parameters and `State` fields, saving and loading)
- `WebViewFields` trait implementation (where the event queue of the web UI is, the connection of the declared senders and events to it, the page's model types)
- `WebViewDispatch` trait implementation, `#[beamer::model]` only: passes the web UI's `invoke()` calls and events to the model's `WebViewHandler` when it has one (see [WEBVIEW.md](WEBVIEW.md#answering-the-web-ui))
- `ParameterGroups` trait implementation (parameter groups)
- `Default` implementation (`State` fields and fields without an attribute get their own default)
- The ids of every parameter: its path as text and the hash of the path as the number hosts see (see [Parameter Ids](#parameter-ids))
- Compile-time detection of duplicate ids in a struct

The generated `Default` takes every parameter from its attribute, so each one needs what its type needs:

- `FloatParameter`: `name`, `default` and `range`. `kind = "percent"` and `kind = "pan"` default to 0.0..=1.0 and -1.0..=1.0; a `range` replaces that.
- `IntParameter`: `name`, `default` and `range`.
- `BoolParameter`: `name` and `default`, or only `bypass`.
- `EnumParameter`: `name`. Its default is the variant marked `#[default]`, or else the first.

A model or group needs at least one `#[parameter]`, `#[nested]`, `#[state]`, `#[value]`, `#[stream]` or `#[event]` field, or the attribute reports a compile error.

A field cannot have `#[cfg]`: the attribute runs before `#[cfg]` is applied to the fields, so put the whole struct behind the `#[cfg]` instead.

**Writing `Default` yourself:** a model with a plain field whose type has no `Default`, or with a parameter that is set up by hand, uses `#[beamer::model(no_default)]` (or `#[beamer::group(no_default)]`). Your `Default` then has to do what the generated one does after building the value: call `assign_ids("")` to give the parameters their ids and `set_group_ids()` to give them their groups. The attributes decide both: `assign_ids` replaces what `with_id` set and `set_group_ids()` what `with_group` set, putting a parameter without `group` into the group of its struct.

```rust
#[beamer::model(no_default)]
pub struct SamplerModel {
    #[parameter(id = "gain", name = "Gain", default = 0.0, range = 0.0..=1.0)]
    pub gain: FloatParameter,

    #[nested(group = "Layer")]
    pub layer: LayerGroup,

    // A handle without a `Default` of its own.
    pub library: Mutex<SampleLibrary>,
}

impl Default for SamplerModel {
    fn default() -> Self {
        let mut model = Self {
            gain: FloatParameter::new("Gain", 0.0, 0.0..=1.0),
            layer: LayerGroup::default(),
            library: Mutex::new(SampleLibrary::open_default()),
        };
        model.assign_ids("");
        model.set_group_ids();
        model
    }
}
```

#### Declarative Attributes

| Attribute | Description | Required |
|-----------|-------------|----------|
| `id = "..."` | String ID (its path is hashed to u32, see [Parameter Ids](#parameter-ids)) | Yes |
| `name = "..."` | Display name in DAW | For Default (see above) |
| `default = <value>` | Default value (float, int or bool) | For Default (see above) |
| `range = start..=end` | Value range | For Default (see above) |
| `kind = "..."` | Unit type (see below) | Optional |
| `group = "..."` | Visual grouping without a nested group; in a `#[beamer::group]` a group inside that group | Optional |
| `short_name = "..."` | Short name for constrained UIs | Optional |
| `step = <value>` | Discrete step size (FloatParameter only): values snap to the steps and show their decimals | Optional |
| `smoothing = "exp:5.0"` | Parameter smoothing (`exp` or `linear`, FloatParameter only) | Optional |
| `bypass` | Mark as bypass parameter (BoolParameter only) | Optional |

**Kind Values:** `db`, `db_log`, `db_log_offset`, `hz`, `ms`, `seconds`, `percent`, `pan`, `ratio`, `linear`, `semitones`, `note_number`

- `db_log` - Power curve (exponent 2.0) for more resolution near 0 dB (use for thresholds)
- `db_log_offset` - True logarithmic mapping for dB ranges (geometric mean at midpoint)
- `note_number` - A MIDI note number shown as its name: 60 (middle C) is C3, or C4 with `midi.middle_c = "C4"` in `Config.toml`. A typed name ("F#1", "Db3") or number is read back

`semitones` and `note_number` are for `IntParameter`, the other kinds for `FloatParameter`: a kind on the wrong type is a compile error. `BoolParameter` and `EnumParameter` take no kind. `percent` values are fractions (0.5 is 50%).

Supported field types: `FloatParameter`, `IntParameter`, `BoolParameter` and `EnumParameter<E>` with `#[parameter]`, a `#[beamer::group]` struct with `#[nested]` and `State<T>` with `#[state]` (see [State Beyond Parameters](#state-beyond-parameters)). A field without an attribute is not a parameter and is not saved.

#### Parameter Types

**FloatParameter**: Continuous floating-point parameter:

```rust
// Linear range.
let freq = FloatParameter::new("Frequency", 1000.0, 20.0..=20000.0);

// Decibel range (stores dB, use as_linear() for DSP).
let gain = FloatParameter::db("Gain", 0.0, -60.0..=12.0);

// In DSP code:
// 0 dB is 1.0, -6 dB is about 0.5.
let amplitude = gain.as_linear();
// Returns dB for display.
let db_value = gain.get();
```

**IntParameter**: Integer parameter:

```rust
let voices = IntParameter::new("Voices", 8, 1..=64);
```

**BoolParameter**: Toggle parameter:

```rust
let bypass = BoolParameter::new("Bypass", false);
```

**EnumParameter**: Discrete choice parameter:

```rust
use beamer::prelude::*;

#[derive(Copy, Clone, PartialEq, EnumParameter)]
pub enum FilterType {
    #[name = "Low Pass"]
    LowPass,
    #[default]
    #[name = "High Pass"]
    HighPass,
    #[name = "Band Pass"]
    BandPass,
    // Uses "Notch" as display name.
    Notch,
}

#[beamer::model]
pub struct FilterModel {
    #[parameter(id = "filter_type", name = "Filter Type")]
    pub filter_type: EnumParameter<FilterType>,
}

// In DSP code:
match self.model.filter_type.get() {
    FilterType::LowPass => { /* ... */ }
    FilterType::HighPass => { /* ... */ }
    FilterType::BandPass => { /* ... */ }
    FilterType::Notch => { /* ... */ }
}
```

The `#[derive(EnumParameter)]` macro generates the `EnumParameterValue` trait implementation.

| Attribute | Purpose |
|-----------|---------|
| `#[name = "..."]` | Display name for variant (defaults to identifier) |
| `#[default]` | Mark as default variant (defaults to first) |

EnumParameter constructors:

| Constructor | Purpose |
|-------------|---------|
| `EnumParameter::new(name)` | Uses `#[default]` variant or first |
| `EnumParameter::with_value(name, variant)` | Explicit default override |

#### Builder Methods

Every parameter type has builder methods for customization. Chain these after constructors:

**FloatParameter Builder Methods:**

| Method | Description |
|--------|-------------|
| `.with_id(id)` | Set parameter ID, up to `0x7FFFFFFF` (the macro sets it from the path) |
| `.with_string_id(id)` | Set the string ID (the macro sets it from the path) |
| `.with_short_name(name)` | Short name for constrained UIs |
| `.with_group(group_id)` | Assign to parameter group (its id is `group_id(path)`; the macro sets it from the `group` attribute and the path) |
| `.with_unit(unit)` | Unit type hint for AU hosts (`ParameterUnit`) |
| `.with_step_size(size)` | Enable discrete stepping (e.g., 0.5 dB increments): values snap to the steps and show their decimals |
| `.with_precision(n)` | Display precision (decimal places) |
| `.with_formatter(fmt)` | Replace formatter entirely |
| `.with_smoother(style)` | Add parameter smoothing |
| `.readonly()` | Make parameter read-only |
| `.non_automatable()` | Disable automation |

**IntParameter Builder Methods:**

| Method | Description |
|--------|-------------|
| `.with_id(id)` | Set parameter ID, up to `0x7FFFFFFF` (the macro sets it from the path) |
| `.with_string_id(id)` | Set the string ID (the macro sets it from the path) |
| `.with_short_name(name)` | Short name for constrained UIs |
| `.with_group(group_id)` | Assign to parameter group (its id is `group_id(path)`; the macro sets it from the `group` attribute and the path) |
| `.with_unit(unit)` | Unit type hint for AU hosts (`ParameterUnit`) |
| `.with_precision(n)` | Display precision (for Float formatter) |
| `.with_formatter(fmt)` | Replace formatter entirely |
| `.readonly()` | Make parameter read-only |
| `.non_automatable()` | Disable automation |

`BoolParameter` and `EnumParameter` take `with_id`, `with_string_id`, `with_short_name`, `with_group`, `with_unit`, `readonly` and `non_automatable`.

**Precision and Formatter Customization:**

```rust
// High-precision gain for mastering plugins.
let gain = FloatParameter::db("Output", 0.0, -12.0..=12.0)
    // Shows "-0.50 dB" instead of "-0.5 dB".
    .with_precision(2);

// Milliseconds with integer display.
let attack = FloatParameter::ms("Attack", 10.0, 0.1..=100.0)
    // Shows "10" instead of "10.0".
    .with_precision(0);

// Completely custom formatter.
let ratio = FloatParameter::new("Ratio", 4.0, 1.0..=20.0)
    // Shows "4.0:1".
    .with_formatter(Formatter::Ratio { precision: 1 });

// Chain multiple builder methods.
let volume = FloatParameter::db("Volume", 0.0, -60.0..=12.0)
    .with_step_size(0.5)
    .with_precision(2)
    .with_smoother(SmoothingStyle::Exponential(5.0));
```

**Note:** Formatters without precision fields (`Pan`, `Boolean`, `Semitones`, `NoteNumber`) ignore `.with_precision()` calls. A frequency without a precision scales to kHz ("440", "1.50k"); with one it shows Hz with that many decimals ("442.5", "1500.0"). A pan shows "L 30", "C" and "R 30"; a typed value may also put the side after the number ("30L") or leave it out, as a number on the shown scale: "-30" is L 30, "1" is R 1.

**Steps:** a parameter with a step (`step = 0.1` or `.with_step_size(0.1)`) reads only the values on its steps, counted from the range's minimum; the maximum counts as a step, also when it lies between two. A value is snapped when it is set and wherever it is read (`get()`, the display text, the target a smoother moves towards), so it reads back exactly: 440.0, not 439.99999999999983 after a log mapping. A normalized value a host sets is stored as that of the nearest step too. The display shows the decimals of the steps: a step of 0.1 Hz shows "442.5", a step of 1 ms shows "10", a step of 0.005 on a percentage shows "12.5". A `.with_precision()` after the step overrides it. Hosts see a parameter with a step as continuous (a step count of 0): a host spreads steps evenly over the normalized range, which a mapping that is not linear (`hz`, `db_log`) does not, so its steps would skip or double some. Every position of a continuous host control snaps to the nearest step. The controls of a web UI move it by whole steps, which the plugin works out (`_beamer/parameterStepToNormalized`, see [WEBVIEW.md](WEBVIEW.md)).

#### Parameter Smoothing

Avoid zipper noise during automation by adding smoothing to parameters:

```rust
// Add smoother during parameter creation.
let gain = FloatParameter::db("Gain", 0.0, -60.0..=12.0)
    // 5ms time constant.
    .with_smoother(SmoothingStyle::Exponential(5.0));
```

**Smoothing Styles:**

| Style | Behavior | Use Case |
|-------|----------|----------|
| `SmoothingStyle::None` | Instant (default) | Non-audio parameters |
| `SmoothingStyle::Linear(ms)` | Linear ramp | Predictable timing |
| `SmoothingStyle::Exponential(ms)` | One-pole IIR, can cross zero | dB gain, most musical parameters |
| `SmoothingStyle::Logarithmic(ms)` | Log-domain, positive values only | Frequencies (Hz), other positive-only parameters |

**Sample Rate:**

The framework sets the host's sample rate on the smoothers before it calls `prepare()`, so a plugin that processes at the host's rate has nothing to do.

If your plugin uses oversampling, set the rate it actually processes at in `prepare()`:

```rust
impl Model for MyModel {
    type Setup = SampleRate;
    type Processor = MyProcessor;

    fn prepare(self: Arc<Self>, setup: SampleRate) -> MyProcessor {
        self.set_sample_rate(setup.hz() * OVERSAMPLING_FACTOR as f64);
        MyProcessor {
            sample_rate: setup.hz(),
            model: self,
        }
    }
}
```

**Per-Sample Processing:**

```rust
fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, _context: &ProcessContext) {
    for index in 0..buffer.num_samples() {
        // Advances smoother, once per sample for all channels.
        let gain = self.model.gain.tick_smoothed() as f32;
        for channel in buffer.channels_mut() {
            channel[index] *= gain;
        }
    }
}
```

**Block Processing:**

```rust
fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, _context: &ProcessContext) {
    // Current value, no advance.
    let gain = self.model.gain.smoothed();
    self.model.gain.skip_smoothing(buffer.num_samples());

    buffer.apply_gain(gain as f32);
}
```

**Buffer Fill:**

```rust
let mut gain_buffer = [0.0f32; 512];
let len = buffer.num_samples().min(512);
self.model.gain.fill_smoothed_f32(&mut gain_buffer[..len]);
// Use gain_buffer[i] per sample.
```

**Smoothing API:**

| Method | Description |
|--------|-------------|
| `.with_smoother(style)` | Builder: add smoothing to parameter |
| `.set_sample_rate(sr)` | Set the processing rate (only needed when it differs from the host's) |
| `.tick_smoothed()` | Advance smoother, return value (per-sample) |
| `.smoothed()` | Get current value without advancing |
| `.skip_smoothing(n)` | Skip n samples (block processing) |
| `.fill_smoothed(buf)` | Fill a `&mut [f64]` with smoothed values |
| `.smoothed_f32()` / `.tick_smoothed_f32()` / `.fill_smoothed_f32(buf)` | The f32 variants of the above |
| `.is_smoothing()` | Check if currently ramping |
| `.reset_smoothing()` | Reset to current value (no ramp) |

**Thread Safety Note:**

Smoothing methods take `&self`, like the methods that read and write the value: a smoother keeps its state in atomics too. They are still meant for the audio thread only. Calling them from a second thread at the same time is memory-safe, but the two disturb each other's ramp.

**Automatic Reset on State Load:**

When a host loads a state, the framework calls `reset_smoothing()` on the audio thread at the start of the next block, so that the loaded values apply at once instead of ramping in.

#### Sample-Accurate Automation

By default the framework applies the parameter changes a host sends with a block before one `process()` call for the whole block. A change then lands up to a block early, which a smoother hides for most parameters.

A plugin that reads parameters at events, such as a setting applied to each note or a level read once per hit, sets `sample_accurate_automation = true` in `Config.toml`. Both formats then apply each change where it belongs in the block: a step at its sample and a ramp at its start (see below). A block runs as sub-blocks that start at the changes, each with its own `process_midi()` and `process()` call.

- `context.num_samples` and the buffers give the length of each call, which is a single sample when two changes are one sample apart. Work done once per call, such as an FFT frame, an oversampling stage or coefficients computed per block, has to handle any length from 1 sample up to the maximum. Hosts send blocks of varying size anyway.
- The MIDI of each call has offsets relative to its start. `context.transport` is moved to its first sample (positions in samples and quarter notes plus the samples to the next MIDI clock).
- Changes at the same sample start one sub-block together. MIDI does not split a block. MIDI at or after the end of a block, which a host should not send, reaches the last call at its last sample.
- A ramp's end value applies at the start of the ramp; the parameter's smoother moves towards it. A ramp is an AU ramp event, or a VST3 queue segment between two points (the first segment starts at the start of the block). A VST3 segment of one sample is a jump, which a host sends as the old value and the new value one sample later: the new value applies at its point. A ramp from the start of a block to its end therefore runs as one call.
- A discrete parameter (`IntParameter`, `BoolParameter` or `EnumParameter`) has no smoother, so a VST3 ramp changes it at each sample where the line reaches the next step: a ramp from step 0 at the start of a block to step 1 at sample 32 changes it at sample 16.
- A change that leaves a parameter at the value it holds splits nothing, such as a value that rounds to the step a discrete parameter is already at.
- The cost is an extra pair of calls for each change at its own sample while automation moves: an AU parameter event, a VST3 jump or a VST3 point inside the block. Without automation a block runs as one call either way.

The `drum-synth` and `midi-transform` examples set it.

#### Flat Parameter Grouping

Use `group = "..."` to organize parameters into logical groups without nested group structs:

```rust
#[beamer::model]
pub struct SynthesizerModel {
    #[parameter(id = "cutoff", name = "Cutoff", default = 1000.0, range = 20.0..=20000.0, kind = "hz", group = "Filter")]
    pub cutoff: FloatParameter,

    #[parameter(id = "reso", name = "Resonance", default = 0.5, range = 0.0..=1.0, group = "Filter")]
    pub resonance: FloatParameter,

    #[parameter(id = "gain", name = "Gain", default = 0.0, range = -60.0..=12.0, kind = "db", group = "Output")]
    pub gain: FloatParameter,
}

// Access is flat: model.cutoff, model.resonance, model.gain.
// Groups appear in DAW automation lanes and parameter lists.
// Note: Most DAWs don't display groups in the main plugin UI.
```

**Flat vs Nested Grouping:**

| Feature | Flat (`group = "..."`) | Nested (`#[nested(...)]`) |
|---------|------------------------|---------------------------|
| Struct layout | Single struct | Separate struct per group |
| Access pattern | `model.cutoff` | `model.filter.cutoff` |
| Reusability | N/A | Same struct reusable |
| Complexity | Simple | More structure |

Choose flat grouping for simple organization; nested groups for reusable parameter collections.

#### Nested Parameter Groups

Use `#[nested]` to organize parameters into separate `#[beamer::group]` structs, which hosts show as groups (VST3 units):

```rust
#[beamer::model]
pub struct SynthesizerModel {
    #[parameter(id = "master", name = "Master", default = 0.0, range = -60.0..=12.0, kind = "db")]
    pub master: FloatParameter,

    #[nested(group = "Filter")]
    pub filter: FilterGroup,

    #[nested(group = "Amp Envelope")]
    pub amp_env: EnvelopeGroup,
}

#[beamer::group]
pub struct FilterGroup {
    #[parameter(id = "cutoff", name = "Cutoff", default = 1000.0, range = 20.0..=20000.0, kind = "hz")]
    pub cutoff: FloatParameter,

    #[parameter(id = "resonance", name = "Resonance", default = 0.5, range = 0.0..=1.0)]
    pub resonance: FloatParameter,
}

#[beamer::group]
pub struct EnvelopeGroup {
    #[parameter(id = "attack", name = "Attack", default = 10.0, range = 0.1..=1000.0, kind = "ms")]
    pub attack: FloatParameter,

    #[parameter(id = "release", name = "Release", default = 100.0, range = 0.1..=5000.0, kind = "ms")]
    pub release: FloatParameter,
}
```

With declarative attributes, `set_group_ids()` is called automatically in the generated `Default` implementation.

A flat group works in a nested group too: there it is a group inside the nested one. An oscillator whose tuning parameters form a group shows "Tuning" under "Osc 1" and again under "Osc 2":

```rust
#[beamer::group]
pub struct OscGroup {
    #[parameter(id = "shape", name = "Shape", default = 0.5, range = 0.0..=1.0)]
    pub shape: FloatParameter,

    #[parameter(id = "pitch", name = "Pitch", default = 0, range = -24..=24, group = "Tuning")]
    pub pitch: IntParameter,

    #[parameter(id = "fine", name = "Fine", default = 0.0, range = -1.0..=1.0, group = "Tuning")]
    pub fine: FloatParameter,
}

#[beamer::model]
pub struct DualOscModel {
    #[nested(group = "Osc 1")]
    pub osc1: OscGroup,

    #[nested(group = "Osc 2")]
    pub osc2: OscGroup,
}
```

A group's id, which AUv3 hosts see in the key path of a parameter, is the FNV-1a hash of its path kept to 31 bits: the name of a flat group behind the path of its struct (`Filter` in the model, `osc1/Tuning` in the nested field `osc1`), the field path of a nested group (`filter`, or `osc1/filter` one level down). `#[beamer::model]` gives the ids of its groups as constants, which hold when the model is the root of the plugin: `SynthesizerModel::GROUP_FILTER` for the nested field `filter`, `PARAMETER_GROUP_FILTER` for a flat group named "Filter". A `#[beamer::group]` has no constants, as the ids of its groups depend on the field it sits in. The constant of a flat group keeps the letters and digits of its name in capitals, with one underscore for each run of other characters ("Amp & Filter" gives `PARAMETER_GROUP_AMP_FILTER`). An empty or blank group name, a name without a letter or digit and, in a model, two names with one constant ("My Group" and "my_group") are compile errors. Adding, removing or moving a group leaves the ids of the other groups alone (a nested group that moves takes the groups inside it along, which get new paths). Renaming a flat group or the field of a nested group gives it another id; the display name of a nested group can change freely. Two groups with one id, a group with id 0 (the root) and a parameter in a group the plugin does not list are refused like parameter ids that clash (see below). VST3 hosts get the groups as units numbered 1, 2, 3 in the order the groups are declared (a flat group where its first parameter is, a nested group with the groups inside it right after it), as Cubase shows units in the order of their ids. The units keep the nesting; hosts record automation by parameter id, not by unit. AUv2 hosts get the groups as clumps, numbered the same way. Clumps do not nest, so a group inside a group becomes a clump of its own, named by the path of its group names ("Osc 1 / Envelope"). AUv3 hosts get the groups one level deep with the same names, as Apple's generic view for an AUv3 (`AUGenericViewController`) crashes on a group inside a group. There a group without parameters of its own is left out. The AUv3 groups come in the order of their first parameters. The parameters are listed in the order of the fields: a nested group's parameters where its field is, a flat group's parameters together where its first parameter is.

#### Parameter Ids

A parameter is known by its path: the `id` of its attribute, behind the names of the nested fields it sits in. The `/` separates the segments of the path, so an `id` cannot contain one (a compile error). The same holds for the `id` of a `State` field, which also cannot be empty.

```
"master"              - parameter of the root struct
"filter/cutoff"       - parameter in the nested field `filter`
"osc1/filter/res"     - deeply nested parameter
```

The path is used in every place that names a parameter:

| Where | What is used |
|-------|--------------|
| Host (automation, parameter list) | The FNV-1a hash of the path kept to 31 bits (VST3 reserves higher ids for the host), a `u32`. Read it with `model.filter.cutoff.id()`. |
| Saved state | The path |
| WebView | The path as `stringId` |

The same nested group can therefore be used in several fields. Each use has its own paths and its own host ids:

```rust
#[nested(group = "Osc 1")]
pub osc1: OscGroup,

// The same struct with other paths: "osc1/attack" and "osc2/attack".
#[nested(group = "Osc 2")]
pub osc2: OscGroup,
```

Paths use the name of the field, not the display name of its group, so renaming a nested group changes nothing for hosts and saved states. Renaming a field or a parameter id does: a host no longer finds its automation and a saved state no longer finds its value. A flat group is different from a nested one: its name is part of its path (the whole path in the model), so renaming it gives its parameters another group id.

The generated `Default` gives all parameters their ids with `assign_ids("")`. A hand-written `Default` (with `no_default`) calls `assign_ids("")` and `set_group_ids()` itself.

Two different paths can have the same hash, although it is unlikely. `#[beamer::model]` reports it at compile time for two ids in one struct. Across nested groups it shows when a plugin instance is created: the plugin does not load. The error names both paths. It is written to standard error and passed to the `log` crate, which a host does not always show, so the dependable way to see it is a test of the plugin that calls the same check:

```rust
#[test]
fn test_parameter_ids_are_unique() {
    let model = SynthesizerModel::default();
    beamer::core::parameter_types::check_unique_ids(&model).unwrap();
}
```

Give one of the two parameters another id.

The VST3 wrapper also refuses a parameter whose host id is one it uses for its own parameters: the MIDI controllers (`0x10000000` to `0x1000081F`) and the program change parameter (`0x20000000`). The same goes for an id above `0x7FFFFFFF`, which only a parameter with an id of its own from `with_id` can have. The error names the parameter.

#### State Serialization Format

The state of a plugin is the state of its model. It is saved as a list of entries, one per field, each under a path. All numbers are little-endian:

```
Header:  42 4D 52 53 | version: u32 = 1 | payload length: u32
Entry:   kind: u8 | path length: u16 | path: utf8 | value length: u32 | value

kind 1   a parameter: the normalized value as f64
kind 2   a State field: its value as JSON
kind 3   the selected factory preset: its index as u32, with an empty path

Path examples:
- "gain"              - top-level parameter or state, by its id
- "filter/cutoff"     - parameter in the nested field `filter`
- "osc1/filter/res"   - deeply nested parameter
```

The paths are the ones described under [Parameter Ids](#parameter-ids). A `State` field has a path of the same form, built from its `#[state(id = "...")]`.

An entry of kind 3 is not a field. The VST3 wrapper writes it for a plugin with factory presets, so that a host shows the same program after opening a project again (see [MIDI Program Change Mapping](#midi-program-change-mapping)). The AU wrappers neither write nor read it.

Loading follows these rules:

- Empty data changes nothing. Data with another header or version, or data that is cut off, is refused as a whole and changes nothing.
- Every field takes the value of its entry. A field without a usable entry goes back to its default (a `State` to the value it was created with), so the result of a load depends on the saved data alone.
- An entry that no field asks for is skipped. Parameter values are clamped to 0.0-1.0.

The format is defined in one place, `beamer::core::state_format`.

#### State Beyond Parameters

Not everything a plugin has to remember is a number a host can automate: the path of a loaded sample, a table the user drew, a setting of the editor. Such values go into `State` fields of the model:

```rust
#[beamer::model]
pub struct SamplerModel {
    #[parameter(id = "gain", name = "Gain", default = 0.0, range = -60.0..=12.0, kind = "db")]
    pub gain: FloatParameter,

    #[state(id = "sample_path")]
    pub sample_path: State<String>,
}
```

A `State<T>` is saved and loaded with the parameters, under its id. Ids of states and parameters share one namespace. Like a parameter id, a state id has to stay the same from one version of a plugin to the next.

The value is set as a whole by host and UI threads and read by the audio thread through a reader:

```rust
// On a host or UI thread, for example in on_invoke().
model.sample_path.set(String::from("kick.wav"));
let current: Arc<String> = model.sample_path.get();

// In prepare(): the audio thread's end, taken before `self` moves into the
// processor.
fn prepare(self: Arc<Self>, _: SampleRate) -> SamplerProcessor {
    SamplerProcessor {
        sample_path: self.sample_path.reader(),
        model: self,
        // ...
    }
}

// In process(): takes no lock, does not allocate and does not free.
if let Some(path) = self.sample_path.changed() {
    // The value was set since the last call, by the plugin or by a loaded state.
}
let path = self.sample_path.current();
```

| Method | Thread | Description |
|--------|--------|-------------|
| `state.set(value)` | Host, UI | Replace the value |
| `state.get()` | Host, UI | The current value as an `Arc<T>` |
| `state.generation()` | Any | How often the value was set |
| `state.reader()` | Host (in `prepare()`) | Create the audio thread's reader |
| `reader.changed()` | Audio | A value that was set since the last call, once |
| `reader.latest()` | Audio | Take over a new value if there is one and return the current |
| `reader.current()` | Audio | The value the reader took over last |

A web UI reaches every `State` field by its path without any code in the plugin: `__BEAMER__.state` reads and sets it and tells the UI when it changes, also behind its back (see [State Methods](WEBVIEW.md#state-methods)).

**What `T` can be:** any `Send + Sync` type that derives serde's `Serialize` and `Deserialize`. A generated `Default` of the model needs `Default` for it too. The value is saved as JSON. A plugin whose page has generated model types derives `TypeScript` for `T` as well, so that the page knows the value's type (see [Model Types](WEBVIEW.md#model-types)); without the derive the page reads the value as `unknown`. A plugin without a serde dependency of its own derives through the re-export:

```rust
use beamer::serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
#[serde(crate = "beamer::serde")]
pub struct Sample {
    pub path: String,
    pub root_note: u8,
}
```

JSON cannot hold floats that are not finite (NaN, infinity): a value that contains one does not come back from a saved state. Debug builds report the first one a `State` saves. A `HashMap` is saved in a different order each time, so use a `BTreeMap` where the saved bytes should be stable.

**Defaults:** the generated `Default` creates a state with `T::default()`. That is also the value it goes back to when a saved state has no entry for it. A model whose `Default` is written by hand (with `no_default`) creates its states itself, with `State::new(value)`: that value is then the default. It also initializes its fields without an attribute.

**Data that is not saved:** A `Handover<T>` is the same hand-over without the saving, for data the plugin derives from its state, such as the decoded audio of a sample. A field without an attribute is not part of the parameters or the saved state, so a `Handover` can sit next to the parameters:

```rust
#[beamer::model]
pub struct SamplerModel {
    // ...
    #[state(id = "sample_path")]
    pub sample_path: State<String>,

    // Set by a background thread that decoded the file.
    pub decoded: Handover<Vec<f32>>,
}
```

**Threads:** `set()` may wait for another thread that sets the same value and may free memory, so it is not for the audio thread. The audio thread only reads. In debug builds, a call of `get()`, `set()`, `reader()`, `reset()`, `save()` or `load()` from `process()` panics and names the call; release builds do not check. A value the reader no longer uses is released by a later `set()` or when the reader goes away with the Processor, on a host thread. The `webview-demo` example keeps its pan law in a `State` and shows it in its web UI.

**The other way:** Data the audio thread produces for the web UI (a meter, a spectrum, a scrolling history) goes through a sender: the model declares a `#[value]` or `#[stream]` field and makes the sender from it in `prepare()` (see [Data from the Audio Thread](WEBVIEW.md#data-from-the-audio-thread)).

**Telling the host:** A host learns that the user changed a parameter through its edits. A change of a `State` field is not an edit, so while the editor is open the VST3 wrapper checks for one at each sync tick (60 times a second) and tells the host that the plugin state changed (`IComponentHandler2::setDirty`), whichever thread set the field. The host can then offer to save the project. A state the host loads does not count as a change.

Audio Units have no such call, so their wrappers do not tell the host. The nearest thing, a change notification for `kAudioUnitProperty_ClassInfo` in an AUv2 or for the `fullState` property in an AUv3, does not make Reaper mark the project as modified. In practice both hosts that were tried still ask: Logic asks to save on closing even when nothing changed; Reaper marks the project as modified whenever a plugin window closes. The fields are always saved with the plugin state when the user saves the project. A plugin that needs every Audio Unit host to ask keeps such a value in a parameter instead.

#### Curves

A `Curve` is a curve through points the user places, for a `State` field: a velocity curve, the response of a controller, a transfer function. It maps a value from 0.0 to 1.0 to another one from 0.0 to 1.0. Before the first point the curve holds that point's value, after the last one too. Between its points it runs as its shape says, which belongs to the whole curve:

| Shape | JSON | Between its points |
|-------|------|--------------------|
| `CurveShape::Linear` | `linear` | Straight lines from point to point |
| `CurveShape::Monotone` (the default) | `monotone` | A monotone cubic (Fritsch-Carlson): smooth at every point, but between two points it stays between their values, so it never falls where the points rise |
| `CurveShape::CatmullRom` | `catmull_rom` | Smooth through every point with the slope of its two neighbors. Can overshoot a point and turn back |
| `CurveShape::Natural` | `natural` | Smooth through every point with no bend at the two ends. Can overshoot a point and turn back |
| `CurveShape::BSpline` | `b_spline` | Through the first and the last point only, drawn toward the others and inside their hull. Two points give a line, three a quadratic, more a cubic |
| `CurveShape::Bezier` | `bezier` | Through every point with the two handles of each. An automatic handle follows the monotone slope, so with only automatic handles the curve is the monotone one |
| `CurveShape::Bend` | `bend` | An exponential bow per segment, as the bend of its first point says (from `-Curve::MAX_BEND` to `Curve::MAX_BEND`, 0.98). A positive bend starts fast. Stays between the values of its points |

Whatever the shape, the value stays from 0.0 to 1.0: a shape that overshoots is clamped there. A point holds its bend and its two Bezier handles whatever the shape, so switching to another shape and back loses nothing.

```rust
#[beamer::group]
pub struct VelocityGroup {
    #[parameter(id = "enabled", name = "Enabled", default = true)]
    pub enabled: BoolParameter,

    // A straight line from (0, 0) to (1, 1) by default, which changes nothing.
    #[state(id = "curve")]
    pub curve: State<Curve>,
}

// In prepare():
velocity_curve: self.velocity.curve.reader(),

// In process_midi(): allocates nothing and takes no lock.
let curve = self.velocity_curve.latest();
let velocity = curve.value_at(note_on.velocity as f64) as f32;
```

| Item | Description |
|------|-------------|
| `Curve::new(shape, points)` | A curve, or a `CurveError` when the points make none |
| `Curve::identity()` | The straight line from (0, 0) to (1, 1), also `Curve::default()` |
| `curve.value_at(x)` | The value at `x`, from 0.0 to 1.0. A NaN gives the value of the first point |
| `curve.points()`, `curve.shape()` | The points sorted by x, the shape |
| `CurvePoint::new(x, y)` | A point, both coordinates from 0.0 to 1.0, straight after it, with automatic aligned handles |
| `point.with_bend(bend)` | The point with the bend of the segment after it, for `CurveShape::Bend` |
| `point.with_handles(before, after)` | The point with its Bezier handles, each an `Option<CurveHandle>`; `None` makes one automatic |
| `point.with_aligned(aligned)` | The point with its handles aligned or not: aligned handles keep opposite directions when an editor moves one (true by default) |
| `CurveHandle::new(dx, dy)` | A Bezier handle as an offset from its point: the one before it points left (`dx` at most 0.0), the one after it right |

**Checked on the way in:** a curve needs at least two points, sorted by x with no two closer than `Curve::MIN_POINT_DISTANCE` (1e-9), both coordinates from 0.0 to 1.0, each bend from `-Curve::MAX_BEND` to `Curve::MAX_BEND` and each handle finite and pointing away from its point. A handle may reach beyond its segment or above 1.0: it is kept as set, while the curve uses it scaled along its direction until its x stays within the segment and its y within 0.0 to 1.0, so the curve stays a function of x. `Curve::new()` checks this and so does loading from JSON, so a saved state or a web UI cannot hand the audio thread a broken curve. A saved entry that does not fit is logged and the field goes back to its default. A value the page sets that does not fit is answered with the value in effect.

**JSON:** a curve is saved and reaches the page as its shape and its points: `{"shape":"monotone","points":[{"x":0.0,"y":0.0},{"x":1.0,"y":1.0}]}`. A point leaves out what it does not set (a bend of 0.0, automatic handles, aligned handles), otherwise it reads `{"x":0.5,"y":0.7,"bend":0.4,"before":{"dx":-0.1,"dy":-0.05},"aligned":false}`; a handle that is null is automatic. The generated model types of a page declare `Curve`, `CurveShape`, `CurvePoint` and `CurveHandle`, with no derive in the plugin.

**Limits:** both axes are 0.0 to 1.0; another range, such as -1.0 to 1.0 for a waveshaper or note numbers, is mapped by the plugin. A curve is a function of x: each input has one output, so no loops or free paths. `value_at()` is cheap and allocates nothing: a search among the points and a few multiplications, for B-spline and Bezier a fixed 48 halvings to find where the curve reaches the value. Everything else is computed when the curve is created, so it can run per sample; a plugin that calls it for every sample of a block may fill a table of its own when the curve changes.

**In the editor:** the page draws the curve and edits its points itself, then sets the field as a whole. To draw what the processor plays it computes the same shapes: the editor of the `midi-transform` example has them in TypeScript (`webview/src/curve/`) together with the edits of a point editor that keep the points valid. A point added from the keyboard goes on the curve, which keeps the sound exactly for Linear and Bend (the segment's bend is split in two). Bezier keeps it too (the segment is split at the new point, whose handles and its neighbors' take the split's values) unless both handles of the segment reach over most of it: a handle of the split may then reach past its part and is shortened, so the curve changes near the new point, by several velocities when both handles reach over nearly all of the segment. For Monotone, Catmull-Rom and Natural the curve around it changes slightly, a B-spline gets the new control point between its two neighbors. Removing a point merges the bends of its two segments. The editor's tests check the shapes against values of the Rust tests.

#### Low-Level Traits

For manual control, implement `Parameters` (the parameters: iteration, ids, groups, smoothing; `count()`, `iter()` and `by_id()` are required), `ParameterGroups` (the group tree; an empty impl is enough without groups), `Saved`, `WebViewFields`, `WebViewDispatch` (a model only, not a group) and `Default` directly. An empty `impl Saved` saves the parameters under their numeric ids. If the struct has `State` fields, override in `Saved`: `save_entries()` and `load_entries()` to save and load them as well (`writer.state(path, &field)` and `entries.load_state(path, &field)`), `state_generation()` to return the sum of their `generation()`s and `for_each_state()` to visit each with its path. A web UI reaches them through that method. An empty `impl WebViewFields` is for a struct without a queue or declared senders and events; a struct with a `WebViewEventQueue` returns it from `webview_queue()`; one with declared fields connects them in `connect_webview()`. Its `describe_model_types()` lists the `State` fields, senders and events with their types for the page's generated model types (see [Model Types](WEBVIEW.md#model-types)). The default lists none, so a page with generated model types can name none of them: list each with `types.state(join_path(prefix, "pan_law"), std::any::type_name::<PanLaw>(), None, |types| Some(PanLaw::type_script(types)))`. `types.value()`, `types.stream()` and `types.event()` take the same arguments. An empty `impl WebViewDispatch` rejects every `invoke()` call of the web UI and ignores its events; a model with a `WebViewHandler` forwards to it instead. The default `assign_ids()` of `Parameters` does nothing, so hand-written parameters get their ids with `.with_id()`.

Every `Parameters` is also a `ParameterStore`: the parameters as the host sees them, looked up through `Parameters`. A store that keeps values without parameter objects implements `ParameterStore` directly. For a `Parameters`, `info(index)` walks the parameters and allocates. It is for listing them on host and editor threads, never per frame or on the audio thread. `info_by_id()` looks one up through `by_id()` and does not allocate. The trait and the metadata it returns:

```rust
pub trait ParameterStore: Send + Sync {
    fn count(&self) -> usize;
    fn info(&self, index: usize) -> Option<&ParameterInfo>;
    fn get_normalized(&self, id: ParameterId) -> ParameterValue;
    fn set_normalized(&self, id: ParameterId, value: ParameterValue);
    fn normalized_to_string(&self, id: ParameterId, normalized: ParameterValue) -> String;
    fn string_to_normalized(&self, id: ParameterId, string: &str) -> Option<ParameterValue>;
    fn normalized_to_plain(&self, id: ParameterId, normalized: ParameterValue) -> ParameterValue;
    fn plain_to_normalized(&self, id: ParameterId, plain: ParameterValue) -> ParameterValue;

    // Defaults provided.
    fn formatter_kind(&self, id: ParameterId) -> &'static str;
    fn info_by_id(&self, id: ParameterId) -> Option<&ParameterInfo>;
}

pub struct ParameterInfo {
    pub id: ParameterId,
    // The path of the parameter (see Parameter Ids).
    pub string_id: Cow<'static, str>,
    pub name: &'static str,
    pub short_name: &'static str,
    pub units: &'static str,
    // Unit type hint for AU hosts (checkbox, dropdown and so on).
    pub unit: ParameterUnit,
    pub default_normalized: ParameterValue,
    pub step_count: i32,
    pub flags: ParameterFlags,
    // Parameter group (0 = root).
    pub group_id: GroupId,
}

pub struct ParameterFlags {
    pub can_automate: bool,
    pub is_readonly: bool,
    // Maps to VST3 kIsBypass; an Audio Unit host's bypass sets it too
    // (see Soft Bypass).
    pub is_bypass: bool,
    // Display as dropdown list (for enums).
    pub is_list: bool,
    // Hide from DAW parameter list (used for internal parameters).
    pub is_hidden: bool,
}

impl ParameterInfo {
    /// Convenience constructor for bypass parameters.
    pub const fn bypass(id: ParameterId) -> Self;
}
```

### Model Trait

The `Model` trait is implemented by the model struct: what every thread shares and the plugin as the host sees it (buses, MIDI behavior and factory presets). The framework creates the model with the plugin instance and keeps it in one `Arc` for as long as the instance lives. When the host provides audio setup information, the framework calls `prepare()` with a clone of that `Arc` to create a `Processor`.

```rust
pub trait Model: Saved + Default + 'static {
    /// Setup type for prepare() - determines what info is needed
    type Setup: PluginSetup;

    /// The prepared processor type
    type Processor: Processor;

    /// The factory presets, none by default (see Factory Presets).
    const PRESETS: &'static [Preset<Self>] = &[];

    /// The channel layouts the plugin supports, the default first. They
    /// give the bus count and the channels of each bus (see Switching
    /// Buses). A plugin without audio input, such as most instruments and
    /// generators, lists layouts without input buses. An Audio Unit always
    /// has an output: one without any bus gets a stereo output in the AU
    /// formats.
    const LAYOUTS: &'static [Layout] = &[Layout::STEREO];

    /// Create a processor for the audio setup. Runs on a host thread and may
    /// allocate. The smoothers already have the host's sample rate. Called
    /// again when the setup changes: the previous processor is dropped first.
    fn prepare(self: Arc<Self>, setup: Self::Setup) -> Self::Processor;

    // Name, type and default state of each bus (defaults: "Input" and
    // "Output" main buses, "Aux n" aux buses off by default). The answers
    // must stay the same for the life of an instance.
    fn input_bus_info(&self, index: usize) -> Option<BusInfo>;
    fn output_bus_info(&self, index: usize) -> Option<BusInfo>;

    /// Whether the plugin can process with these buses on (see Switching
    /// Buses). The default accepts every combination.
    fn supports_buses(&self, buses: &ActiveBuses) -> bool { true }

    /// The controllers to read from the context (see MIDI Controllers).
    fn midi_cc_config(&self) -> Option<MidiCcConfig> { None }

    // MIDI mapping and learn, note expression, keyswitch and MPE methods,
    // all with defaults (see MIDI Reference).
}
```

`#[beamer::model]` implements the supertraits (all but `Default` with `no_default`); the plugin writes `impl Model` (see [Two-Struct Pattern](#two-struct-pattern) for a complete example). The answers to the web UI's `invoke()` calls and events are methods in an impl block marked `#[beamer::handler]`, which generates `WebViewHandler` (see [WEBVIEW.md](WEBVIEW.md#answering-the-web-ui)).

`prepare()` gets the model's `Arc`. The processor keeps it, or only the readers and values it needs. Take readers before `self` moves into the processor: `Processor { pan_law: self.pan_law.reader(), model: self }`, in that order; the other order does not compile. The model keeps answering the host while audio runs. Its methods are called from host threads, never from the audio thread (the functions of its factory presets may be). Several host threads may use it at the same time: a model is `Sync`. Every method other than `prepare()` takes `&self`, also the ones that change something, such as `on_midi_learn()`: they keep what they change in a `State` field of the model, an atomic or a `Mutex`.

**Plugins with DSP state** add fields to the Processor:

```rust
pub struct DelayProcessor {
    model: Arc<DelayModel>,
    // Always valid.
    sample_rate: f64,
    // Always allocated.
    buffer: Vec<f64>,
    write_pos: usize,
}
```

#### PluginSetup Types

Request exactly what your plugin needs using composable types:

| Type | When to Use | Value |
|------|-------------|-------|
| `()` | Stateless plugins (gain, pan) | - |
| `SampleRate` | Most plugins (delay, filter, envelope) | `f64` via `.hz()` |
| `MaxBufferSize` | FFT, lookahead | `usize` |
| `MainInputChannels` | Per-channel input processing | `u32` |
| `MainOutputChannels` | Per-channel output state | `u32` |
| `ActiveBuses` | Sidechain-aware and multi-bus processing | struct |
| `ProcessMode` | Offline quality settings | enum |

For IDE autocomplete, use `beamer::setup::*` to import all available types.

Compose up to five types using a tuple:

```rust
// Simple plugin - no setup needed.
impl Model for GainModel {
    type Setup = ();
    type Processor = GainProcessor;
    fn prepare(self: Arc<Self>, _: ()) -> GainProcessor {
        GainProcessor { model: self }
    }
}

// Plugin needing sample rate (delays, filters, envelopes).
impl Model for DelayModel {
    type Setup = SampleRate;
    type Processor = DelayProcessor;
    fn prepare(self: Arc<Self>, sample_rate: SampleRate) -> DelayProcessor {
        DelayProcessor {
            sample_rate: sample_rate.hz(),
            /* DSP state... */
            model: self,
        }
    }
}

// Plugin needing multiple setup values.
impl Model for FftModel {
    type Setup = (SampleRate, MaxBufferSize);
    type Processor = FftProcessor;
    fn prepare(self: Arc<Self>, (sr, mbs): (SampleRate, MaxBufferSize)) -> FftProcessor {
        FftProcessor {
            sample_rate: sr.hz(),
            fft_buffer: vec![0.0; mbs.0],
            model: self,
        }
    }
}
```

#### Channel Layouts

`LAYOUTS` lists the combinations of buses and channels the plugin supports, the default first. A host picks one of them, for example a mono layout on a mono track:

```rust
impl Model for DelayModel {
    // Stereo by default. On a mono track the delay runs mono or, as a
    // mono to stereo insert, spreads the mono input over both channels.
    const LAYOUTS: &'static [Layout] = &[Layout::STEREO, Layout::MONO, Layout::MONO_TO_STEREO];
    // ...
}
```

A `Layout` has one `BusLayout` per bus, the main bus first:

- `BusLayout::Set(set)`: exactly that `ChannelSet`. `BusLayout::MONO` and `BusLayout::STEREO` are the common ones.
- `BusLayout::Any`: any set of 1 to 32 channels. The bus starts stereo.
- `BusLayout::SameAsMainInput`: an output bus with as many channels as the main input, in any set of that count.

| Constant | Inputs | Outputs |
|----------|--------|---------|
| `Layout::STEREO` (the default) | stereo | stereo |
| `Layout::MONO` | mono | mono |
| `Layout::MONO_TO_STEREO` | mono | stereo |
| `Layout::MATCHED` | any | as many as the input |
| `Layout::INSTRUMENT_STEREO` | none | stereo |
| `Layout::INSTRUMENT_MONO` | none | mono |

A layout with aux buses spells them out: `Layout { inputs: &[BusLayout::MONO, BusLayout::STEREO], outputs: &[BusLayout::MONO] }` is a mono effect with a stereo sidechain.

The sets name their channels in the order the plugin gets them, the same in every format:

| `ChannelSet` | Channels |
|--------------|----------|
| `Mono` | 1 |
| `Stereo` | L R |
| `Lcr` | L R C |
| `Quad` | L R Ls Rs |
| `Surround50` | L R C Ls Rs |
| `Surround51` | L R C LFE Ls Rs |
| `Surround70` | L R C Lrs Rrs Lss Rss |
| `Surround71` | L R C LFE Lrs Rrs Lss Rss |
| `Surround714` | 7.1 and Ltf Rtf Ltr Rtr |
| `Ambisonic(order)` | (order + 1)² channels in ACN order (SN3D), orders 1 to 4 |
| `Discrete(n)` | n channels without speaker positions |

In 7.0 and 7.1 the rear pair (Lrs Rrs) comes before the side pair (Lss Rss). Where a host orders the channels otherwise (Apple's 7.x layouts have the side pair first), the Audio Unit wrappers reorder them for the plugin.

How a host picks a layout:

- VST3: the host proposes a speaker arrangement per bus (`setBusArrangements()`). When a listed layout allows the arrangements and `supports_buses()` accepts them, they apply. Otherwise the plugin takes the nearest listed layout it supports and the host reads it back.
- Audio Unit: the plugin reports one channel capability per layout (the main input and output) and the channel layouts each bus takes. The host sets a stream format and optionally a channel layout per bus. Each is checked against the layouts when it is set, the combination of all buses when the host initializes the unit (AUv2) or allocates its render resources (AUv3). A combination no layout allows fails with `kAudioUnitErr_FormatNotSupported`.

The plugin is prepared again when the layout changes. It learns the channels from its setup: `MainInputChannels` and `MainOutputChannels` give the main channel counts, `ActiveBuses` the set of every bus (`input_set(bus)`, `output_set(bus)`). A plugin with state per channel sizes it there:

```rust
impl Model for EqualizerModel {
    type Setup = (SampleRate, MainOutputChannels);
    type Processor = EqualizerProcessor;
    const LAYOUTS: &'static [Layout] = &[Layout::STEREO, Layout::MONO];

    fn prepare(self: Arc<Self>, (sr, channels): (SampleRate, MainOutputChannels)) -> EqualizerProcessor {
        EqualizerProcessor {
            sample_rate: sr.hz(),
            states: vec![ChannelState::default(); channels.0 as usize],
            model: self,
        }
    }
}
```

With more outputs than inputs (mono to stereo) the extra main channels start silent; `Buffer::num_input_channels()` gives the input's channel count (see [Main Buffer](#main-buffer)).

#### Switching Buses

A plugin declares its buses with `LAYOUTS`, `input_bus_info()` and `output_bus_info()`. The layouts give the bus count and the channels of each bus, one `BusLayout` per bus. Bus 0 of each direction is the main bus, the others are aux buses (a sidechain, extra outputs). The bus info gives the name, the type and the default state: `BusInfo::main(name)` declares a main bus, `BusInfo::aux(name)` an aux bus that is off until the host switches it on (`is_default_active` is false). An aux bus that starts on sets the field: `BusInfo { is_default_active: true, ..BusInfo::aux("Sidechain") }`.

```rust
impl Model for CompressorModel {
    // Stereo in and out with a stereo sidechain as input bus 1.
    const LAYOUTS: &'static [Layout] = &[Layout {
        inputs: &[BusLayout::STEREO, BusLayout::STEREO],
        outputs: &[BusLayout::STEREO],
    }];

    fn input_bus_info(&self, index: usize) -> Option<BusInfo> {
        match index {
            0 => Some(BusInfo::main("Input")),
            1 => Some(BusInfo::aux("Sidechain")),
            _ => None,
        }
    }
    // ...
}
```

Hosts show the name with the bus: VST3 reports it in the bus info, an Audio Unit as the name of its element. An Audio Unit host may rename a bus; the plugin state keeps the new name.

A plugin declares at most 16 buses per direction (`MAX_BUSES`) with at most 32 channels each (`MAX_CHANNELS`). Every layout has the same number of buses. `#[beamer::export]` checks the layouts when the plugin is compiled; the wrappers refuse a model with more buses or channels. The plugin starts with the first layout; a host can pick another (see [Channel Layouts](#channel-layouts)).

A host switches aux buses on and off. The plugin is prepared with the buses that are on: it requests `ActiveBuses` in its setup. When the host switches a bus, the plugin is prepared again.

```rust
impl Model for CompressorModel {
    type Setup = (SampleRate, ActiveBuses);
    type Processor = CompressorProcessor;
    fn prepare(self: Arc<Self>, (sr, buses): (SampleRate, ActiveBuses)) -> CompressorProcessor {
        CompressorProcessor {
            sample_rate: sr.hz(),
            // Input bus 1 is the sidechain.
            has_sidechain: buses.is_input_on(1),
            model: self,
        }
    }
}
```

`input(bus)` and `output(bus)` give the channel count of a bus that is on, `input_set(bus)` and `output_set(bus)` its `ChannelSet`, `is_input_on(bus)` and `is_output_on(bus)` whether it is on, `input_bus_count()` and `output_bus_count()` the declared buses, on or off.

A plugin that cannot process some combination refuses it in `supports_buses()`:

```rust
fn supports_buses(&self, buses: &ActiveBuses) -> bool {
    // The detector output needs the sidechain.
    buses.is_input_on(1) || !buses.is_output_on(1)
}
```

It is called on a host thread before the plugin is prepared, with the main buses on. A plugin that refuses keeps the last combination it accepted. It starts with the declared default without being asked. The host is not refused. The wrapper bridges the difference instead:

- A bus the host switched off but the plugin keeps on reads silence (input) or renders into memory that is dropped (output).
- A bus the host switched on but the plugin keeps off is ignored (input) or silent (output).

In `process()`, `AuxiliaryBuffers::input(n)` and `output(n)` (aux bus n, bus n + 1 of the declaration) are `None` for a bus that is off and have the prepared channel count for one that is on. In an Audio Unit an input without a source for a render call (a sidechain the host connects nothing to) has no samples and is `None` for that call, so a plugin checks the buffer as well.

The main buses are always on: a host request to switch one off is bridged. How hosts switch buses in each format:

| Format | A host switches a bus with | At first | Takes effect |
|--------|----------------------------|----------|--------------|
| VST3 | `activateBus()` | as declared (`kDefaultActive` from `is_default_active`) | at the next `setupProcessing()` or `setActive(true)` |
| AUv2 | a stream format with 0 channels on an aux bus (the element count is fixed) | every bus on | at the next Initialize |
| AUv3 | (not switched) | every bus on | - |

An AUv3 host has no way to switch a bus for the plugin's preparation: the `enabled` flag of a bus follows the input connections (Apple's bridge for AUv2 hosts sets it from them, also while audio runs) and is not set on outputs by every host. The wrapper sets it from the declaration when it creates the buses and does not read it.

### Processor Trait

The `Processor` trait is what the audio thread owns: ready for real-time audio processing. It is created by `Model::prepare()` and dropped when the host releases the audio resources or changes the setup. What has to outlive a Processor, or be seen by other threads, belongs in the model.

```rust
pub trait Processor: Send + 'static {
    /// Process audio. Called on the audio thread.
    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &ProcessContext,
    );

    /// Process MIDI events. Called right before every process() call,
    /// with the events of that call, timed from its first sample. For MIDI
    /// effects and MIDI output: an instrument plays the same events in
    /// process() from context.midi_input().
    fn process_midi(&mut self, input: &[MidiEvent], output: &mut MidiBuffer) {
        // Default: pass through.
        for event in input {
            output.push(*event);
        }
    }

    /// Tail length in samples (for reverbs, delays).
    /// Called on the audio thread for every block.
    fn tail_samples(&self) -> u32 { 0 }

    /// Latency in samples (for lookahead).
    /// Called on the audio thread for every block.
    fn latency_samples(&self) -> u32 { 0 }

    /// The largest latency in samples the plugin will report with this
    /// setup. Read on a host thread after prepare().
    fn max_latency_samples(&self) -> u32 { self.latency_samples() }

    /// Called when plugin is activated/deactivated.
    /// Reset DSP state when active == true. Must be realtime-safe.
    fn set_active(&mut self, active: bool) { }

    /// Bypass crossfade duration in samples.
    /// Called on the audio thread for every block.
    fn bypass_ramp_samples(&self) -> u32 { 64 }

    /// Whether this plugin supports f64 processing natively.
    fn supports_double_precision(&self) -> bool { false }

    /// Process audio in f64. Only called if supports_double_precision() is true.
    fn process_f64(
        &mut self,
        buffer: &mut Buffer<f64>,
        aux: &mut AuxiliaryBuffers<f64>,
        context: &ProcessContext,
    ) {
        // Default: converts to f32, calls process() and converts back.
        // The format wrappers do not use it for a plugin without f64
        // support: they convert themselves (with buffers they allocated
        // in advance) and call process().
    }
}
```

**State:** The state a host saves and restores is the state of the model: its parameters and its `State` fields (see [State Beyond Parameters](#state-beyond-parameters)). `#[beamer::model]` generates saving and loading; the wrappers call it directly: a `Processor` has no state methods.

**When to implement `set_active()`:** Plugins with internal DSP state (delay lines, filter histories, envelopes, oscillator phases) should override `set_active()` and reset that state when `active == true`. Hosts call `setActive(false)` followed by `setActive(true)` to request a full state reset. Plugins without internal state (simple gain, pan) can use the default empty implementation. A plugin with a `BypassHandler` calls its `reset()` there too.

**What runs where:** While audio runs, the processor belongs to the audio thread. A host saves and loads the state, asks for latency and tail or requests a reset from its own threads at the same time. None of that touches the processor:

- The state is read from and written to the model, whose parameter values are atomic and whose `State` fields are shared.
- `latency_samples()`, `tail_samples()` and `bypass_ramp_samples()` are called on the audio thread for every block. The host gets the values of the most recent block, so they must be realtime-safe. A latency that changes reaches the host after the block that changed it: the wrapper tells it on its main thread (a VST3 host restarts the plugin, an Audio Unit host reads the new latency and tail).
- An Audio Unit host's reset runs as `set_active(false)` then `set_active(true)` on the audio thread, at the start of the next block. `set_active()` must therefore be realtime-safe: no allocation, no locks.

#### Plugin Lifecycle

The model lives as long as the plugin instance. A Processor exists while the host has audio set up:

```
    ┌───────────────────────────────────────────────┐
    │  Model (created with the instance)            │
    │  held by the framework in one Arc             │
    └───────┬───────────────────────────────▲───────┘
            │ audio setup arrives           │
            │ prepare(clone of the Arc)     │ still there
            ▼                               │
    ┌─────────────────┐                     │
    │  Processor      │◄── process()        │
    │  (prepared)     │    calls            │
    └───────┬─────────┘                     │
            │ setup changes or audio        │
            │ resources are released        │
            ▼                               │
         dropped ───────────────────────────┘
         (the next prepare() creates a new one)
```

A `Processor` can only come from `prepare()`, so it is always fully initialized and `process()` never needs `Option<T>` unwrapping or placeholder checks. A Processor is dropped on a host thread, never on the audio thread. See [ARCHITECTURE.md](../ARCHITECTURE.md#design-rationale) for detailed rationale.

#### Allocation Check

Allocating or freeing memory in `process()` can take a lock or wait for the system, so the audio may drop out. On a fast machine that is seldom audible, so the mistake is easy to miss: a `Vec` that grows, a `format!`, a `Box`, a `collect()` or dropping the last `Arc` of a value. The `allocation-check` feature of `beamer` catches it in debug builds:

```toml
[dependencies]
beamer = { path = "../beamer/crates/beamer", features = ["allocation-check"] }
```

`#[beamer::export]` then installs a global allocator that counts the allocations and frees made while the plugin processes. A call that made any is logged with the stack of its first one, each place once. The report goes to the plugin's log (see [Logging](#logging)), at level `error`; with the check on, the logger is installed also without `log_level`. Release builds are not changed. The examples have the feature on.

```
process() made 1 allocation and 1 free in one call. On the audio thread that can make the audio drop out. The first allocation was at:
    <gain::GainProcessor>::process_generic::<f32> (gain/src/lib.rs:81)
    <gain::GainProcessor as beamer_core::plugin::Processor>::process (gain/src/lib.rs:99)
    ...
```

`beamer::allocation_check` changes what happens and helps in tests:

| Function | Purpose |
|----------|---------|
| `set_reaction(Reaction::Log)` | Log and keep running (default) |
| `set_reaction(Reaction::Panic)` | Log, then panic when the call returns. For tests: in a host an Audio Unit stops rendering, a VST3 host aborts |
| `set_reaction(Reaction::Abort)` | Abort at the allocation, so that a debugger stops with the stack of the audio thread |
| `set_check_frees(false)` | Leave frees out (default: checked). A value made on another thread and dropped in `process()` frees its memory there |
| `permit_allocations(\|\| ...)` | Run code that may allocate on purpose, such as a measurement in a debug build |
| `count_in_process(\|\| ...)` | Run code as `process()` runs and return its `AllocationCounts`, without the reaction |
| `is_active()` | Whether the check runs: a debug build with the feature |

A test of the processor (the gain example has it):

```rust
use beamer::allocation_check;

#[test]
fn test_process_neither_allocates_nor_frees() {
    let mut processor = Arc::new(GainModel::default()).prepare(());
    let mut left = [0.5f32; 64];
    let mut right = [0.5f32; 64];
    let mut buffer = Buffer::new([&mut left[..], &mut right[..]], std::iter::empty(), 2, 64);
    let mut aux = AuxiliaryBuffers::empty();
    let context = ProcessContext::with_empty_transport(48_000.0, 64);

    let (_, counts) = allocation_check::count_in_process(|| {
        processor.process(&mut buffer, &mut aux, &context);
    });
    if allocation_check::is_active() {
        assert!(counts.is_empty(), "{counts:?}");
    }
}
```

The check sees what goes through the plugin's Rust allocator. Memory that the host or system libraries allocate, locks and other waits are not seen. A plugin that installs a global allocator of its own cannot use the feature: a binary has one. With the feature the wrappers install Beamer's logger when the plugin is loaded, so a plugin with a logger of its own that it installs later loses it in debug builds (as in a diagnostics build).

### Factory Presets

Factory presets let plugins provide built-in presets that appear in host preset menus (e.g., Logic's preset browser, VST3 program changes). Users can browse and load these presets without needing separate preset files.

#### Writing Presets

A factory preset is a name and a function that sets parameters of the model. The presets of a plugin are `Model::PRESETS`, a `const` slice that is empty by default:

```rust
#[beamer::export]
#[beamer::model]
pub struct DelayModel {
    #[parameter(id = "sync_mode", name = "Sync Mode")]
    pub sync_mode: EnumParameter<SyncMode>,

    #[parameter(id = "time", name = "Time", default = 250.0, range = 1.0..=2000.0, kind = "ms")]
    pub time_ms: FloatParameter,

    #[parameter(id = "feedback", name = "Feedback", default = 0.4, range = 0.0..=1.0, kind = "percent")]
    pub feedback: FloatParameter,
}

impl Model for DelayModel {
    type Setup = SampleRate;
    type Processor = DelayProcessor;
    const PRESETS: &'static [Preset<Self>] = &[
        Preset::new("Slapback", |m| {
            m.sync_mode.set(SyncMode::Free);
            m.time_ms.set(80.0);
            m.feedback.set(0.2);
        }),
        Preset::new("Eighth Note", |m| {
            m.sync_mode.set(SyncMode::Eighth);
            m.feedback.set(0.45);
        }),
    ];

    fn prepare(self: Arc<Self>, setup: SampleRate) -> DelayProcessor { /* ... */ }
}
```

- Hosts list the presets in the order of the slice
- A long list can live in a `const` of its own, which `PRESETS` names: `const PRESETS: &'static [Preset<Self>] = FACTORY_PRESETS;` (as in the delay and synthesizer examples)
- A preset sets parameters through the fields of the model, with their typed setters: a plain value for a `FloatParameter`, an `i64` for an `IntParameter`, a `bool` for a `BoolParameter` and a variant for an `EnumParameter`. A parameter in a nested group is reached through its field: `m.filter.cutoff.set(800.0)`
- The compiler checks the presets: a misspelled field, a variant that does not exist or a value of the wrong type does not build
- A closure that captures nothing, or a named `fn(&DelayModel)`, can be the function. A named function can share steps between presets or compute values

A host may apply a preset from one of its own threads or from the audio thread (a program change) while audio runs. A preset may therefore only set parameters (their values are atomic) and read immutable data: no allocation, no locks and no `State` fields.

#### Sparse and Full Presets

A preset sets only the parameters it names. The others keep their current values, so in the example above "Eighth Note" leaves the time as it is (a synced delay does not use it).

A preset that should sound the same whatever was loaded before starts with `reset_parameters()`, which sets every parameter, also in nested groups, to its default. `#[beamer::model]` and `#[beamer::group]` generate it without allocation, so a preset can call it on the audio thread:

```rust
Preset::new("Sub Bass", |m| {
    m.reset_parameters();
    m.waveform.set(Waveform::Sine);
    m.transpose.set(-12);
}),
```

#### MIDI Program Change Mapping

When a plugin has factory presets, the AU wrappers map MIDI Program Change (PC) events to presets:

| PC Number | Action |
|-----------|--------|
| 0 | Apply Preset 0 |
| 1 | Apply Preset 1 |
| ... | ... |
| N-1 | Apply Preset N-1 (last preset) |
| ≥N | Pass through to plugin (out of range) |

**Behavior:**
- PC events within the preset range are applied and **filtered out** (not passed to `process_midi()` and not in `context.midi_input()`)
- PC events outside the preset range pass through unchanged
- When multiple PC events arrive in the same buffer, they are processed in order (last one wins)
- Plugins without factory presets pass all PC events through unchanged

This mirrors VST3's `kIsProgramChange` behavior where the host maps program changes to presets automatically. In VST3 a MIDI program change reaches `process_midi()` unchanged. A VST3 host sends the program change as a change of the wrapper's program change parameter, from the edit controller or with a process call. Either way the preset is applied. In a process call it is applied before the changes of single parameters in the same block. The wrapper then reports the parameters the preset changed back to the host. No plugin code changes are required - the framework handles this based on whether factory presets are defined.

A new instance holds the declared parameter defaults; no preset is applied. The AU wrappers report this as the user preset -1 "Untitled". VST3 has no value for "no program", so a host shows the first program. The VST3 wrapper saves the program a host shows with the state and takes it back when the state is loaded, without applying the preset again over the saved values.

### Buffer Types

Beamer provides safe, ergonomic access to audio buffers using a two-buffer architecture. The main `Buffer` holds the main bus, processed in place, while `AuxiliaryBuffers` provides access to sidechains and multi-bus routing.

**Design Goals:**
- Stack-allocated for real-time safety (no heap allocations in `process()`)
- In-place processing of the main bus: a host that gives the same memory for input and output needs no copy
- Support for mono, stereo and surround processing
- Generic over sample type (`f32` or `f64`)

#### Main Buffer

The main buffer has one channel per output channel of the main bus. When `process()` starts, a channel holds the input channel of the same index; when it returns, it holds the output. A channel without an input (mono to stereo) starts silent. An input channel without an output (stereo to mono) is read-only through `unpaired_input(channel)`, indexed by the host's input channel number.

A plugin that needs the input after writing the output copies it first, as `BypassHandler` does for its dry signal. Where the host gives overlapping buffers (an input in the memory of another channel's output, or one memory for two outputs), the format wrapper gives the plugin memory of its own, so its slices never overlap. A channel the host gives no memory keeps its index: an output renders into memory of the wrapper's own whose samples are dropped, an input reads silence.

```rust
/// Main audio buffer (main bus only), processed in place.
/// Generic over sample type S (f32 or f64).
pub struct Buffer<'a, S: Sample = f32> { /* ... */ }

impl<'a, S: Sample> Buffer<'a, S> {
    pub fn num_samples(&self) -> usize;
    /// The main channels (the output channels of the main bus).
    pub fn num_channels(&self) -> usize;
    /// The input channels the host gave, paired and unpaired.
    pub fn num_input_channels(&self) -> usize;
    pub fn is_stereo(&self) -> bool;
    pub fn is_mono(&self) -> bool;
    pub fn channel(&mut self, index: usize) -> &mut [S];
    pub fn channel_checked(&mut self, index: usize) -> Option<&mut [S]>;
    pub fn channels(&self) -> impl Iterator<Item = &[S]>;
    pub fn channels_mut(&mut self) -> impl Iterator<Item = &mut [S]>;
    pub fn unpaired_input(&self, channel: usize) -> &[S];
    pub fn unpaired_inputs(&self) -> impl Iterator<Item = &[S]>;
    pub fn clear(&mut self);
    pub fn apply_gain(&mut self, gain: S);
}
```

#### Auxiliary Buffers

```rust
/// Auxiliary buffers for sidechain and multi-bus.
pub struct AuxiliaryBuffers<'a, S: Sample = f32> { /* ... */ }

impl<'a, S: Sample> AuxiliaryBuffers<'a, S> {
    /// Get the first auxiliary input (typically sidechain).
    pub fn sidechain(&self) -> Option<AuxInput<'_, S>>;

    /// Get auxiliary input by index.
    pub fn input(&self, bus: usize) -> Option<AuxInput<'_, S>>;

    /// Get auxiliary output by index.
    pub fn output(&mut self, bus: usize) -> Option<AuxOutput<'_, 'a, S>>;

    pub fn num_input_buses(&self) -> usize;
    pub fn num_output_buses(&self) -> usize;
    pub fn iter_inputs(&self) -> impl Iterator<Item = AuxInput<'_, S>>;
    pub fn iter_outputs(&mut self) -> impl Iterator<Item = AuxOutput<'_, 'a, S>>;
    pub fn num_samples(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}

/// Immutable view of an auxiliary input bus.
pub struct AuxInput<'a, S: Sample = f32> { /* ... */ }

impl<'a, S: Sample> AuxInput<'a, S> {
    pub fn num_channels(&self) -> usize;
    pub fn num_samples(&self) -> usize;
    pub fn input(&self, index: usize) -> &[S];
    pub fn iter_inputs(&self) -> impl Iterator<Item = &[S]>;
    pub fn sample(&self, channel: usize, index: usize) -> S;
    pub fn rms(&self, channel: usize) -> S;
    pub fn peak(&self, channel: usize) -> S;
    pub fn average(&self, channel: usize) -> S;
}

/// Mutable view of an auxiliary output bus.
/// Two lifetimes resolve variance issues with nested mutable references.
pub struct AuxOutput<'borrow, 'data, S: Sample = f32> { /* ... */ }

impl<'borrow, 'data, S: Sample> AuxOutput<'borrow, 'data, S> {
    pub fn num_channels(&self) -> usize;
    pub fn num_samples(&self) -> usize;
    pub fn output(&mut self, index: usize) -> &mut [S];
    pub fn output_checked(&mut self, index: usize) -> Option<&mut [S]>;
    pub fn iter_outputs(&mut self) -> impl Iterator<Item = &mut [S]>;
    pub fn clear(&mut self);
    pub fn fill(&mut self, value: S);
}
```

A bus keeps its index when buses before it are off. A bus that is off for the plugin has no channels: `input(bus)` and `output(bus)` return `None` for it and `iter_inputs()` and `iter_outputs()` skip it, so the position in the iterator is not always the bus index. `num_input_buses()` and `num_output_buses()` count up to the last bus with channels. See [Switching Buses](#switching-buses) for when a bus is on.

**Why Two Lifetimes for AuxOutput?**

The type `&'a mut [&'a mut T]` is **invariant** because mutable references don't allow lifetime shortening. The solution uses `'borrow` for the outer reference and `'data` for the inner data, allowing the borrow to be shorter while preserving safety.

### ProcessContext and Transport

The `ProcessContext` provides essential timing and transport information for each audio processing call. This includes the sample rate, the length of this call (a sub-block with [sample-accurate automation](#sample-accurate-automation)), the MIDI input of this call and detailed DAW transport state for tempo-synced effects, sequencers and time-based processing.

**What you can do:**
- Sync delays/LFOs to host tempo
- Implement bar/beat-synced effects
- Display timecode in your UI
- Detect loop regions for seamless looping
- Handle SMPTE for post-production

```rust
#[derive(Clone, Debug)]
pub struct ProcessContext<'a> {
    pub sample_rate: f64,
    pub num_samples: usize,
    pub transport: Transport,
    // The MIDI CC state, when the plugin asks for it (see MIDI Controllers).
    midi_cc_state: Option<&'a MidiCcState>,
    // The MIDI input of this call.
    midi_input: &'a [MidiEvent<'a>],
}

impl<'a> ProcessContext<'a> {
    pub fn midi_cc(&self) -> Option<&MidiCcState>;
    // The events process_midi() got right before this call, sorted by
    // sample offset. Empty for a plugin without MIDI input.
    pub fn midi_input(&self) -> &'a [MidiEvent<'a>];
    pub fn samples_per_beat(&self) -> Option<f64>;
    pub fn buffer_duration(&self) -> f64;
    // A value for the log of a diagnostics build. Does nothing otherwise.
    pub fn report_value(&self, name: &'static str, value: f32);
}

#[derive(Copy, Clone, Debug, Default)]
pub struct Transport {
    // Tempo and time signature.
    pub tempo: Option<f64>,
    pub time_sig_numerator: Option<i32>,
    pub time_sig_denominator: Option<i32>,

    // Position.
    pub project_time_samples: Option<i64>,
    pub project_time_beats: Option<f64>,
    pub bar_position_beats: Option<f64>,

    // Loop/Cycle.
    pub cycle_start_beats: Option<f64>,
    pub cycle_end_beats: Option<f64>,

    // Transport state (always valid).
    pub is_playing: bool,
    pub is_recording: bool,
    pub is_cycle_active: bool,

    // Advanced timing.
    pub system_time_ns: Option<i64>,
    pub continuous_time_samples: Option<i64>,
    pub samples_to_next_clock: Option<i32>,

    // SMPTE/Timecode.
    pub smpte_offset_subframes: Option<i32>,
    pub frame_rate: Option<FrameRate>,
}

impl Transport {
    pub fn time_signature(&self) -> Option<(i32, i32)>;
    pub fn cycle_range(&self) -> Option<(f64, f64)>;
    pub fn is_looping(&self) -> bool;
    pub fn has_timing_info(&self) -> bool;
    pub fn has_time_signature(&self) -> bool;
    pub fn smpte_frames(&self) -> Option<(i32, i32)>;
    // The transport of a sub-block that starts this many samples later.
    pub fn advanced_by(&self, samples: usize, sample_rate: f64) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameRate {
    #[default] Fps24,
    Fps25, Fps2997, Fps30,
    Fps2997Drop, Fps30Drop,
    Fps50, Fps5994, Fps60,
    Fps5994Drop, Fps60Drop,
}
```

`report_value` hands a value of the plugin to a diagnostics build (`--diagnostics`, see [Testing in a DAW](BUILDING.md#in-a-daw)), which logs the smallest, largest and last value of each name twice per second, for up to 8 names. In other builds the call does nothing, so it can stay in the code. It is safe in `process()`: no allocation, no lock.

```rust
context.report_value("gain reduction dB", gain_reduction_db);
```

### Sample Trait (f32/f64)

The `Sample` trait lets you write DSP code once and support both `f32` and `f64` processing. This is the recommended pattern for plugins that want to offer native double-precision support.

**Why?** Some DAWs can process audio at 64-bit precision to reduce accumulation of rounding errors in complex processing chains. Plugins that support this can provide better quality in those hosts.

**The Sample Trait:**

```rust
pub trait Sample:
    Copy + Default + Send + Sync + 'static
    + Add<Output = Self> + Sub<Output = Self>
    + Mul<Output = Self> + Div<Output = Self>
    + PartialOrd
{
    const ZERO: Self;
    const ONE: Self;
    fn from_f32(value: f32) -> Self;
    fn to_f32(self) -> f32;
    fn from_f64(value: f64) -> Self;
    fn to_f64(self) -> f64;
    fn abs(self) -> Self;
    fn sqrt(self) -> Self;
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn min(self, other: Self) -> Self;
    fn max(self, other: Self) -> Self;
    fn clamp(self, min: Self, max: Self) -> Self;
}
```

**Pattern: Write generic DSP code once**

```rust
// Model.
#[beamer::model]
pub struct GainModel {
    #[parameter(id = "gain", name = "Gain", default = 0.0, range = -60.0..=12.0, kind = "db")]
    pub gain: FloatParameter,
}

impl Model for GainModel {
    // A plain gain needs no setup. Use SampleRate for delays and
    // MaxBufferSize for FFT.
    type Setup = ();
    type Processor = GainProcessor;
    fn prepare(self: Arc<Self>, _: ()) -> GainProcessor {
        GainProcessor { model: self }
    }
}

// Processor with generic processing method.
pub struct GainProcessor {
    model: Arc<GainModel>,
}

impl GainProcessor {
    // Generic processing - works for both f32 and f64.
    fn process_generic<S: Sample>(
        &mut self,
        buffer: &mut Buffer<S>,
        _aux: &mut AuxiliaryBuffers<S>,
        _context: &ProcessContext,
    ) {
        let gain = S::from_f64(self.model.gain.as_linear());
        for channel in buffer.channels_mut() {
            for sample in channel {
                *sample = *sample * gain;
            }
        }
    }
}

impl Processor for GainProcessor {
    fn process(&mut self, buffer: &mut Buffer, aux: &mut AuxiliaryBuffers, context: &ProcessContext) {
        self.process_generic(buffer, aux, context);
    }

    fn supports_double_precision(&self) -> bool {
        true
    }

    fn process_f64(&mut self, buffer: &mut Buffer<f64>, aux: &mut AuxiliaryBuffers<f64>, context: &ProcessContext) {
        // Same code - just different sample type!
        self.process_generic(buffer, aux, context);
    }
}
```

**When to use f64:**
- Reverbs, delays or effects with long feedback paths (reduces error accumulation)
- Precision EQs or filters
- Scientific/mastering tools
- Any plugin where rounding errors matter over long processing chains

**When f32 is fine:**
- Simple gain/pan/saturation
- Most dynamics processors
- Synthesizers (often limited by oscillator precision anyway)

### Soft Bypass

```rust
pub enum BypassState {
    Active,
    RampingToBypassed,
    Bypassed,
    RampingToActive,
}

/// What action the plugin should take for this buffer.
pub enum BypassAction {
    /// Fully bypassed: nothing to do, the buffer holds the input,
    /// delayed by the latency given to begin().
    Passthrough,
    /// Fully active: run DSP normally.
    Process,
    /// Transitioning: run DSP, then call finish().
    ProcessAndCrossfade,
    /// Processing starts again after a bypass: clear the DSP's memory
    /// (lookahead, envelopes), run DSP, then call finish().
    Resume,
}

pub enum CrossfadeCurve {
    /// Keeps the level of related signals: the right curve for a bypass
    /// whose output follows its input (default). Unrelated signals dip by
    /// up to 3 dB in the middle.
    Linear,
    /// Keeps the level of unrelated signals only; related ones rise by up
    /// to 3 dB in the middle.
    EqualPower,
    /// Keeps the level like Linear, with a gentler start and end.
    SCurve,
}

pub struct BypassHandler { /* ... */ }

impl BypassHandler {
    /// Allocates the rings for the dry signal: call in prepare(), with
    /// MainInputChannels, MaxBufferSize and the largest latency the plugin
    /// will report (0 without latency).
    pub fn new(ramp_samples: u32, curve: CrossfadeCurve, channels: usize, max_buffer_size: usize, max_latency: u32) -> Self;

    /// Begin bypass processing, before anything writes to the buffer, with
    /// the latency of this block. Returns what action to take. Copies the
    /// dry signal; while bypassed it writes it into the buffer, delayed by
    /// the latency.
    pub fn begin<S: Sample>(&mut self, bypassed: bool, latency: u32, buffer: &mut Buffer<S>) -> BypassAction;

    /// Finish bypass processing by applying crossfade.
    /// Call after DSP when begin() returned ProcessAndCrossfade or Resume.
    pub fn finish<S: Sample>(&mut self, buffer: &mut Buffer<S>);

    /// The shortest warm-up after a bypass, for DSP whose memory reaches
    /// further back than its latency. The warm-up is this or the latency,
    /// whichever is longer.
    pub fn set_warmup_samples(&mut self, samples: u32);
    pub fn warmup_samples(&self) -> u32;

    /// Clear the dry signal and finish any transition: call where the DSP
    /// is reset, in set_active(). Realtime-safe.
    pub fn reset(&mut self);

    pub fn state(&self) -> BypassState;
    pub fn ramp_samples(&self) -> u32;
}
```

**Usage:**

```rust
#[beamer::model]
pub struct ReverbModel {
    // The bypass flag tells hosts this is the plugin's bypass parameter.
    #[parameter(id = "bypass", bypass)]
    pub bypass: BoolParameter,
    // ... other parameters
}

// The processor holds the model and the DSP state.
struct ReverbProcessor {
    model: Arc<ReverbModel>,
    bypass_handler: BypassHandler,
    // ... other reverb state
}

impl Processor for ReverbProcessor {
    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, _context: &ProcessContext) {
        let is_bypassed = self.model.bypass.get();
        let latency = self.latency_samples();

        match self.bypass_handler.begin(is_bypassed, latency, buffer) {
            BypassAction::Passthrough => {
                // The buffer holds the input, delayed by the latency.
            }
            BypassAction::Process => {
                self.process_reverb(buffer);
            }
            BypassAction::ProcessAndCrossfade => {
                self.process_reverb(buffer);
                self.bypass_handler.finish(buffer);
            }
            BypassAction::Resume => {
                // The reverb did not run while bypassed: start it clean.
                self.clear_reverb();
                self.process_reverb(buffer);
                self.bypass_handler.finish(buffer);
            }
        }
    }

    fn set_active(&mut self, active: bool) {
        if active {
            self.clear_reverb();
            self.bypass_handler.reset();
        }
    }

    // Tells the host how long the crossfade takes.
    fn bypass_ramp_samples(&self) -> u32 {
        self.bypass_handler.ramp_samples()
    }
}
```

**Why Split API?** The split pattern (begin/finish) avoids Rust borrow checker conflicts that occur with closure-based APIs when your DSP code needs to access `&mut self`.

**Host bypass:** A host's own bypass button sets the parameter with the `bypass` flag: a VST3 host through the flag, an Audio Unit host through its bypass property (`kAudioUnitProperty_BypassEffect`, `shouldBypassEffect`). The plugin keeps processing while bypassed, so the handler ramps and delays the host's bypass too. A change from the plugin side (its editor, automation, a loaded state) reaches an Audio Unit host's bypass after the block that made it; a host that does not render while stopped hears of it with the first block of playback. The plugin also keeps receiving MIDI: a MIDI effect or instrument passes it on or ends its notes itself. An Audio Unit without a bypass parameter is bypassed by the wrapper, which leaves the plugin out and passes the input on, delayed by the plugin's latency (up to `max_latency_samples()`) so that the track stays aligned.

**Latency:** A plugin with latency passes `latency_samples()` to `begin()` and the largest latency it will report to `new()`. The handler delays the dry signal by it, in the crossfade and while bypassed: the two signals do not comb-filter and the bypassed track stays aligned with the host's delay compensation.

**Warm-up:** The DSP does not run while bypassed, so what it holds is from before the bypass. When bypass ends, `begin()` returns `Resume`: clear that memory, then process. The handler keeps the delayed dry signal until the DSP has run for the latency (or the longer warm-up of `set_warmup_samples()`), then crossfades. Without latency or warm-up the crossfade starts at once.

---

> **See Also:** For format-specific details, see [Format Notes](#format-notes). Bundle layouts are described in [BUILDING.md](BUILDING.md).

---

## MIDI Reference

The basic event types (`MidiEvent`, `MidiEventKind`, `NoteOn`, `NoteOff`, `PolyPressure`, `ControlChange`, `PitchBend`, `ChannelPressure`, `ProgramChange`, `ParameterNumber`, `ParameterChange` and `ParameterNumberKind`), `MidiBuffer` and `MidiCcConfig` are in the prelude. The other event types (`NoteExpressionValue`, `NoteExpressionInt`, `NoteExpressionText`, `ChordInfo` and `ScaleInfo`) and the helpers for note expression, keyswitches, physical UI mapping, MPE, values and CCs (`NoteExpressionTypeInfo`, `NoteExpressionTypeFlags`, `KeyswitchInfo`, `PhysicalUIMap`, `MpeInputDeviceSettings`, `note_id`, `note_id_parts`, `editor_note_id`, `tuning_semitones`, `tuning_value`, the `cc`, `rpn`, `scale`, `note_expression` and `keyswitch_type` modules and the 14-bit functions) are not: import them from `beamer::core`.

### Event Types

The event types are `Copy`: passing an event on copies it without allocating. The lifetime of `MidiEvent` and `MidiEventKind` is that of the payload a SysEx event borrows (see [SysEx Handling](#sysex-handling)).

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiEvent<'a> {
    pub sample_offset: u32,
    pub event: MidiEventKind<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MidiEventKind<'a> {
    // Note events.
    NoteOn(NoteOn),
    NoteOff(NoteOff),
    PolyPressure(PolyPressure),

    // Channel events.
    ControlChange(ControlChange),
    PitchBend(PitchBend),
    ChannelPressure(ChannelPressure),
    ProgramChange(ProgramChange),
    // An RPN or NRPN change (see RPN and NRPN).
    ParameterNumber(ParameterNumber),

    // Advanced events. A SysEx event holds its payload, without F0 and F7.
    SysEx(&'a [u8]),
    NoteExpressionValue(NoteExpressionValue),
    NoteExpressionInt(NoteExpressionInt),
    NoteExpressionText(NoteExpressionText),
    ChordInfo(ChordInfo),
    ScaleInfo(ScaleInfo),
}
```

#### Note Events

```rust
pub struct NoteOn {
    // 0-15.
    pub channel: MidiChannel,
    // 0-127.
    pub pitch: MidiNote,
    // 0.0-1.0, above 0.
    pub velocity: f32,
    // For tracking: the host's, or note_id(group, channel, pitch).
    pub note_id: NoteId,
    // Cents, for microtonal and per-note pitch.
    pub tuning: f32,
    // Samples (0 = unknown).
    pub length: i32,
}

pub struct NoteOff {
    pub channel: MidiChannel,
    pub pitch: MidiNote,
    pub velocity: f32,
    pub note_id: NoteId,
    pub tuning: f32,
}

pub struct PolyPressure {
    pub channel: MidiChannel,
    pub pitch: MidiNote,
    pub pressure: f64,
    pub note_id: NoteId,
}
```

A note from MIDI input has no ID of its own: the wrappers give it `note_id(group, channel, pitch)` (`group << 11 | channel << 7 | pitch`; the group is that of a Universal MIDI Packet, otherwise 0), as does the VST3 wrapper for a host that sends -1. So one pitch on two channels is two notes; a per-note change finds its note. `note_id_parts(id)` gives the group, channel and pitch back.

A note the plugin's web UI plays (see [Notes for the Processor](WEBVIEW.md#notes-for-the-processor)) has the ID `editor_note_id(channel, pitch)`: `EDITOR_NOTE_ID_START` (-10000) plus `channel << 7 | pitch`. VST3 keeps -10000 to -1000 for a plugin's own notes, which no host uses, so a note of the editor and one of the host stay apart, also at the same pitch.

#### Channel Events

```rust
pub struct ControlChange {
    pub channel: MidiChannel,
    // 0-127.
    pub controller: u8,
    // 0.0-1.0.
    pub value: f64,
}

pub struct PitchBend {
    pub channel: MidiChannel,
    // -1.0 to 1.0, 0.0 is the center.
    pub value: f64,
}

pub struct ChannelPressure {
    pub channel: MidiChannel,
    pub pressure: f64,
}

pub struct ProgramChange {
    pub channel: MidiChannel,
    pub program: u8,
    // MSB << 7 | LSB, if a bank was selected.
    pub bank: Option<u16>,
}
```

#### Values

Controller, pitch bend and pressure values are `f64`, so the 32 bits of MIDI 2.0 arrive whole; velocities are `f32` (MIDI 2.0 has 16 bits). A MIDI 1.0 value is scaled up as MIDI 2.0 does it (min-center-max: shifted up to the center, its bits repeated above), which is what a host does when it translates MIDI 1.0 to 2.0. So a plugin gets the same value either way: 0 is 0.0, 127 is 1.0 and 64 is the center (0x80000000 of 0xFFFFFFFF, a hair above 0.5). Pitch bend reaches -1.0 and 1.0 exactly, with 0.0 at 8192.

The `scale` module has the conversions. For the 7-bit value of a controller, use `scale::to_7bit(value)`, not `(value * 127.0) as u8`, which truncates (0.5000000001 * 127 gives 63). On the way out the wrappers scale down the same way, as MIDI 2.0 does: a value that came in leaves as the same byte, a plugin's `n as f64 / 127.0` leaves as byte `n` and any other value leaves as its top 7 bits (about `floor(value * 128)`: 0.9 is 115).

VST3 hosts send controllers as parameter values they normalize themselves (usually `n / 127`); the VST3 wrapper passes those on as they are; `MidiCcState` holds them. Only the legacy MIDI CC events a VST3 host may send are scaled as above.

#### Constructors

```rust
// Semantic constructors (used by VST3).
MidiEvent::note_on(offset, channel, pitch, velocity, note_id, tuning, length)
MidiEvent::note_off(offset, channel, pitch, velocity, note_id, tuning)
MidiEvent::poly_pressure(offset, channel, pitch, pressure, note_id)
MidiEvent::control_change(offset, channel, controller, value)
MidiEvent::pitch_bend(offset, channel, value)
MidiEvent::channel_pressure(offset, channel, pressure)
MidiEvent::program_change(offset, channel, program, bank)
MidiEvent::parameter_number(offset, change)
MidiEvent::sysex(offset, &payload)
MidiEvent::note_expression_value(offset, note_id, type_id, value)
MidiEvent::note_expression_int(offset, note_id, type_id, value)
// A text or name is cut after the last whole character that fits into
// MAX_EXPRESSION_TEXT_SIZE, MAX_CHORD_NAME_SIZE or MAX_SCALE_NAME_SIZE bytes.
MidiEvent::note_expression_text(offset, note_id, type_id, text)
MidiEvent::chord_info(offset, root, bass_note, mask, name)
MidiEvent::scale_info(offset, root, mask, name)

// Raw MIDI 1.0 byte parsing (used by AU).
MidiEvent::from_midi1_bytes(offset, group, status, channel, data1, data2) -> Option<MidiEvent>
```

**Construction Paths:**
- **Semantic constructors** - Used by VST3 which provides already-parsed event structures
- **Raw byte parsing** (`from_midi1_bytes()`) - Used by AU which provides raw MIDI 1.0 bytes; scales the values (see [Values](#values)), decodes 14-bit pitch bend, gives the note ID and turns a Note On with velocity 0 into a Note Off

Both formats deliver a note-on with velocity 0 as a `NoteOff` with the default release velocity of MIDI 1.0 (64 of 127, 0.5), so a plugin never receives a `NoteOn` with velocity 0.

### MidiBuffer

```rust
pub struct MidiBuffer { /* 1024 events and a SysEx byte pool */ }

impl MidiBuffer {
    // Allocates the buffer with a pool of `sysex_bytes` bytes.
    pub fn new_boxed(sysex_bytes: usize) -> Box<Self>;
    // Copies a SysEx payload into the pool. Returns false when the events
    // or the pool are full and the event was dropped.
    pub fn push(&mut self, event: MidiEvent<'_>) -> bool;
    pub fn iter(&self) -> impl Iterator<Item = &MidiEvent<'_>>;
    pub fn as_slice(&self) -> &[MidiEvent<'_>];
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn clear(&mut self);
    pub fn has_overflowed(&self) -> bool;
    pub fn has_sysex_overflowed(&self) -> bool;
}

impl<'a> MidiEvent<'a> {
    // The event without a borrow, to keep it past the call. None for a
    // SysEx event: copy its payload to keep it.
    pub fn to_static(&self) -> Option<MidiEvent<'static>>;
}
```

The format wrappers also use `remove()`, `framed_sysex()` and `events_mut()`, a view that reorders events and changes their offsets.

### Event Modification

Use `event.with()` to create modified events while preserving the sample offset. Combine with Rust's struct update syntax (`..`) to copy unchanged fields:

```rust
fn process_midi(&mut self, input: &[MidiEvent], output: &mut MidiBuffer) {
    for event in input {
        match &event.event {
            MidiEventKind::NoteOn(note) => {
                output.push(event.with(MidiEventKind::NoteOn(NoteOn {
                    pitch: note.pitch.saturating_add(2).min(127),
                    // Copies channel, velocity, note_id, tuning and length.
                    ..*note
                })));
            }
            MidiEventKind::NoteOff(note) => {
                output.push(event.with(MidiEventKind::NoteOff(NoteOff {
                    pitch: note.pitch.saturating_add(2).min(127),
                    // Copies channel, velocity, note_id and tuning.
                    ..*note
                })));
            }
            _ => {
                output.push(*event);
            }
        }
    }
}
```

Whether a plugin receives and sends MIDI is set in `Config.toml`, so that every format can declare it when the plugin is built. Instruments and MIDI effects receive MIDI and MIDI effects send it, without any setting. An effect turns MIDI input on with `midi.input = true` and any plugin turns MIDI output on with `midi.output = true`. A generator has no MIDI input (a generator played from MIDI is an instrument) and a MIDI effect cannot turn its input off:

```toml
category = "effect"

[midi]
# An effect played from MIDI, such as a vocoder or a gate.
input = true
```

A plugin without MIDI input gets no events in `process_midi()` or in `context.midi_input()`. The MIDI a plugin without MIDI output writes is dropped.

The notes the plugin's web UI plays are MIDI input as well: `process_midi()` and `context.midi_input()` get them at offset 0, after the host's events at that offset (see [Notes for the Processor](WEBVIEW.md#notes-for-the-processor)).

An Audio Unit with MIDI input asks the host for MIDI 1.0 by default; `midi.protocol = "2.0"` asks for MIDI 2.0, with 16-bit velocities, 32-bit controllers, per-note controllers and note attributes. A plugin gets the same events either way (see [Values](#values), [RPN and NRPN](#rpn-and-nrpn) and [MIDI Input](#midi-input)); VST3 hosts send them whatever the setting says.

```toml
category = "instrument"

[midi]
protocol = "2.0"
```

An instrument plays its notes in `process()`, from the same events in `context.midi_input()`, so it does not keep them in between:

```rust
fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &ProcessContext) {
    let events = context.midi_input();
    let mut next = 0;
    for sample in 0..buffer.num_samples() {
        while next < events.len() && events[next].sample_offset as usize <= sample {
            if let MidiEventKind::NoteOn(note) = events[next].event {
                self.start_voice(note.pitch, note.velocity);
            }
            next += 1;
        }
        // Render one sample.
    }
}
```

A plugin that keeps events across calls (an arpeggiator, a MIDI delay) stores `event.to_static()`, which is `None` for a SysEx event: copy its payload to keep it.

### SysEx Handling

A SysEx event holds the payload of a message, without the F0 and F7 that
frame it on the wire. The wrappers take them off incoming messages and add
them to outgoing ones, in AU and VST3.

The payload is borrowed from the `MidiBuffer` the event is in. Each buffer
keeps the SysEx bytes of a block in a pool that is allocated with it, so
reading, passing on and sending SysEx never allocates:

- A plugin reads `MidiEventKind::SysEx(payload)` in `process_midi()` and gets
  a `&[u8]`, valid during that call. To keep a message longer, copy it.
- `output.push(event)` copies the payload into the output buffer's pool, so
  a plugin can send bytes from its own memory: `MidiEvent::sysex(offset,
  &payload)`. A payload that still has its F0 or F7 is framed once.

The pool holds `midi.sysex_bytes_per_block` bytes in each direction (16
KiB by default), counting the F0 and F7 of each message. A message that
does not fit into what is left of it is dropped whole, never cut; the drop
is logged as a warning. A plugin that receives or sends large messages,
such as sample dumps, raises it in `Config.toml`:

```toml
[midi]
sysex_bytes_per_block = 262144
```

**SysEx input in each format:**

- VST3: a data event of type SysEx, at its sample offset.
- AU event lists (both formats, see [MIDI Input](#midi-input)): a message
  comes as SysEx7 packets of up to six bytes. The wrapper puts them
  together, also across render calls, in a buffer of
  `midi.sysex_bytes_per_block` bytes; the message arrives in the render
  call of its last packet, at that packet's offset. A message that is
  malformed, interrupted by another, without a start or longer than the
  buffer is dropped and logged as a warning. One message at a time is put
  together: one of another UMP group that starts meanwhile is dropped.
- AUv2: a host that does not ask for the protocol calls `MusicDeviceSysEx`
  with a complete message and no sample offset, from the render thread or
  another thread. The message arrives at offset 0 of the next render call,
  before the other MIDI of that call. A full queue or a message larger than
  `midi.sysex_bytes_per_block` or 65,535 bytes drops it; the call still
  succeeds.
- AUv3: the system hands an AUv3 that reports a protocol every SysEx
  message as SysEx7 in event lists. A SysEx render event (one complete
  message, at its sample offset) is still read: a message must start with
  F0; one without its F7 is taken as it is. Anything else is dropped.

Measured on macOS 26 with an AUv3 MIDI effect that passes SysEx on. The
limits are in the system's AUv3 code, not in Beamer; they apply to any
AUv3:

- Out of process, a message longer than about 2,040 bytes does not arrive.
- A message of 16,000 bytes sent through the AUv3's schedule block hangs the
  host's thread in the system's event allocator (15,000 bytes still pass).
- Opened through the v2 API, the system's bridge damages SysEx output after
  its first 256 bytes.

The AUv2 has none of these limits. In both AU formats a legacy SysEx
message holds at most 65,535 bytes, since the length fields of their MIDI
structures have 16 bits: longer SysEx output to a host that takes bytes is
dropped and logged as a warning. The AUv2 takes messages up to that size
(and `midi.sysex_bytes_per_block`) in both directions. Output as event
lists (see [MIDI Output](#midi-output)) goes as SysEx7 packets, without
that limit.

### Note Expression (MPE)

```rust
pub mod note_expression {
    // 20 * log10(4 * value) dB: 0.25 is 0 dB.
    pub const VOLUME: u32 = 0;
    // 0.5 is the center.
    pub const PAN: u32 = 1;
    // 240 * (value - 0.5) semitones: 0.5 is none.
    pub const TUNING: u32 = 2;
    pub const VIBRATO: u32 = 3;
    pub const EXPRESSION: u32 = 4;
    pub const BRIGHTNESS: u32 = 5;
    // For NoteExpressionText (VST3).
    pub const TEXT: u32 = 6;
    pub const PHONEME: u32 = 7;
    pub const CUSTOM_START: u32 = 100000;

    // MIDI 2.0 per-note messages without a VST3 type.
    pub const PITCH_BEND: u32 = 300512;
    pub const fn registered(index: u8) -> u32;
    pub const fn assignable(index: u8) -> u32;
}

pub struct NoteExpressionValue {
    pub note_id: NoteId,
    pub expression_type: u32,
    // 0.0-1.0, as VST3 defines it per type.
    pub value: f64,
}
```

A value is VST3's normalized value of its type; a bipolar type (pan, tuning, pitch bend) has its center at 0.5. `tuning_semitones(value)` and `tuning_value(semitones)` convert tuning.

**INoteExpressionController**: Advertise supported expressions:

```rust
impl Model for MyMpeSynthesizerModel {
    // ...

    fn note_expression_count(&self, _bus: i32, _channel: i16) -> usize { 3 }

    fn note_expression_info(&self, _bus: i32, _channel: i16, index: usize)
        -> Option<NoteExpressionTypeInfo>
    {
        match index {
            0 => Some(NoteExpressionTypeInfo::new(note_expression::VOLUME, "Volume", "Vol")),
            1 => Some(NoteExpressionTypeInfo::new(note_expression::PAN, "Pan", "Pan")
                .with_flags(NoteExpressionTypeFlags::IS_BIPOLAR)),
            2 => Some(NoteExpressionTypeInfo::new(note_expression::TUNING, "Tuning", "Tune")
                .with_units("semitones")),
            _ => None,
        }
    }
}
```

**Physical UI Mapping**: Map MPE controllers to expressions:

```rust
fn physical_ui_mappings(&self, _bus: i32, _channel: i16) -> &[PhysicalUIMap] {
    const MAPPINGS: &[PhysicalUIMap] = &[
        PhysicalUIMap::y_axis(note_expression::BRIGHTNESS),
        PhysicalUIMap::pressure(note_expression::EXPRESSION),
    ];
    MAPPINGS
}
```

**MPE Zone Configuration:**

```rust
fn enable_mpe_input_processing(&self, enabled: bool) -> bool { true }
fn set_mpe_input_device_settings(&self, settings: MpeInputDeviceSettings) -> bool { true }

// Presets.
// Master channel 0, member channels 1 to 14.
MpeInputDeviceSettings::lower_zone()
// Master channel 15, member channels 14 to 1.
MpeInputDeviceSettings::upper_zone()
```

### MIDI Controllers (MidiCcConfig)

A plugin with MIDI input (`midi.input`, on by default for instruments and MIDI effects) gets every controller, the pitch bend and the channel pressure as MIDI events in `process_midi()`, on the channel they were sent on. This is the same in every plugin format and needs no code.

`MidiCcConfig` is for a plugin that wants to read the last value of a controller at any time instead of following the events. Name the controllers in `midi_cc_config()` and read them from `context.midi_cc()`, which holds the last value from any channel:

```rust
use beamer::prelude::*;

// 1. Model.
#[beamer::model]
struct SynthesizerModel {
    #[parameter(id = "volume", name = "Volume", default = 0.0, range = -60.0..=12.0, kind = "db")]
    pub volume: FloatParameter,
}

impl Model for SynthesizerModel {
    type Setup = SampleRate;
    type Processor = SynthesizerProcessor;

    fn prepare(self: Arc<Self>, sample_rate: SampleRate) -> SynthesizerProcessor {
        SynthesizerProcessor {
            sample_rate: sample_rate.hz(),
            model: self,
        }
    }

    // Return configuration - framework handles state.
    fn midi_cc_config(&self) -> Option<MidiCcConfig> {
        // Use a preset for common configurations.
        Some(MidiCcConfig::SYNTH_BASIC)

        // Or build a custom configuration:
        // Some(MidiCcConfig::new()
        //     .with_pitch_bend()
        //     .with_mod_wheel()
        //     .with_ccs(&[7, 10, 11, 64]))
    }
}

// 2. Processor.
struct SynthesizerProcessor {
    model: Arc<SynthesizerModel>,
    sample_rate: f64,
}

impl Processor for SynthesizerProcessor {
    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &ProcessContext) {
        // Access CC values directly via ProcessContext.
        if let Some(cc) = context.midi_cc() {
            // -1.0 to 1.0.
            let pitch_bend = cc.pitch_bend();
            // 0.0 to 1.0.
            let mod_wheel = cc.mod_wheel();
            // 0.0 to 1.0.
            let volume = cc.cc(7);
        }
    }
    // ...
}
```

**In VST3:** VST3 has no event for an incoming controller. A host asks the plugin for a parameter per channel and controller (through `IMidiMapping` or the newer `IMidiMapping2`). It sends the values as changes of that parameter. For a plugin with MIDI input the framework offers one for each: 130 controllers on 16 channels, so 2080 hidden parameters after the plugin's own. It turns their changes back into MIDI events. The host sends notes and controllers in separate lists, so the order of a note and a controller at the same sample is lost: the controller goes first, as a pedal is sent ahead of the note it belongs to.

**Presets (const, ready to use):**

| Preset | Controllers Included |
|--------|---------------------|
| `MidiCcConfig::SYNTH_BASIC` | Pitch bend, mod wheel, volume (7), expression (11), sustain (64) |
| `MidiCcConfig::SYNTH_FULL` | Basic + aftertouch, breath (2), pan (10) |
| `MidiCcConfig::EFFECT_BASIC` | Mod wheel, expression (11) |

**Builder Methods (all const fn):**

| Method | Description |
|--------|-------------|
| `.with_pitch_bend()` | Enable pitch bend (±1.0, centered at 0) |
| `.with_aftertouch()` | Enable channel aftertouch (0.0-1.0) |
| `.with_mod_wheel()` | Enable CC 1 (0.0-1.0) |
| `.with_cc(n)` | Enable single CC (0-127). **Panics if n ≥ 128.** |
| `.with_ccs(&[...])` | Enable multiple CCs (not const fn). **Panics if any CC ≥ 128.** |
| `.with_all_ccs()` | Enable all 128 CCs |

> **Note:** `with_cc()` and `with_ccs()` panic on invalid CC numbers (≥128) to catch typos like `.with_cc(130)` at runtime. In const context, this becomes a compile-time error.

**Reading Values via ProcessContext:**

```rust
fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &ProcessContext) {
    if let Some(cc) = context.midi_cc() {
        // -1.0 to 1.0.
        let pitch = cc.pitch_bend();
        // 0.0 to 1.0.
        let mod_whl = cc.mod_wheel();
        // 0.0 to 1.0.
        let volume = cc.cc(7);
    }
}
```

### Manual MIDI Mapping

For custom CC-to-parameter mapping (in a VST3 host such a CC no longer arrives as a MIDI event):

**IMidiMapping**: CC to parameter:

```rust
fn midi_cc_to_parameter(&self, _bus: i32, _channel: i16, cc: u8) -> Option<u32> {
    match cc {
        cc::MOD_WHEEL => Some(self.vibrato.id()),
        cc::EXPRESSION => Some(self.volume.id()),
        _ => None,
    }
}
```

**IMidiLearn:**

```rust
// Host threads share the model, so what MIDI learn changes sits
// behind a Mutex (or in a `State` field, which is also saved).
fn on_midi_learn(&self, _bus: i32, _channel: i16, cc: u8) -> bool {
    let mut learn = self.learn.lock().unwrap();
    if let Some(parameter_id) = learn.parameter.take() {
        learn.map.insert(cc, parameter_id);
        true
    } else {
        false
    }
}
```

**MIDI 2.0:** `midi1_assignments()`, `midi2_assignments()`, `on_midi1_learn()` and `on_midi2_learn()`

### Keyswitch Controller

```rust
fn keyswitch_count(&self, _bus: i32, _channel: i16) -> usize { 2 }

fn keyswitch_info(&self, _bus: i32, _channel: i16, index: usize) -> Option<KeyswitchInfo> {
    match index {
        0 => Some(KeyswitchInfo::new(keyswitch_type::NOTE_ON_KEY, "Sustain", 24)),
        1 => Some(KeyswitchInfo::new(keyswitch_type::NOTE_ON_KEY, "Staccato", 25)),
        _ => None,
    }
}
```

### RPN and NRPN

A plugin gets one `ParameterNumber` event for an RPN or NRPN change, in every format and protocol. MIDI 1.0 sets one with several control changes; the wrappers assemble them (`Midi1Translator`), as a host that translates MIDI 1.0 to 2.0 does:

| MIDI 1.0 | The plugin gets |
|---|---|
| CC 101 and 100 (RPN), 99 and 98 (NRPN) | nothing: they select the parameter |
| CC 6 with a selection | an absolute change: this MSB, LSB 0 |
| CC 38 with a selection | an absolute change: the last MSB with this LSB |
| CC 96, 97 with a selection | a relative change of one 14-bit step up or down |
| CC 6, 38, 96, 97 without a selection | the `ControlChange` |
| the null RPN (127, 127) | nothing: it ends the selection |

The selection lasts across blocks until the null RPN, another selection or a reset. In VST3 a host sends controllers as parameter changes, one queue per controller, so the controllers of one sequence at one offset are put in MIDI's order (selection, data entry MSB, LSB, increment) first. Two sequences for one channel at one offset cannot be told apart there, nor across process calls without samples, where only the latest value of each controller waits for the next block: the last data entry goes to the last selection.

```rust
pub struct ParameterNumber {
    pub channel: MidiChannel,
    // Rpn or Nrpn.
    pub kind: ParameterNumberKind,
    // MSB << 7 | LSB.
    pub parameter: u16,
    pub change: ParameterChange,
}

pub enum ParameterChange {
    // 0.0-1.0: 14 bits from MIDI 1.0 data entry, scaled up; 32 from MIDI 2.0.
    Absolute(f64),
    // A step of the full range: RELATIVE_14BIT_STEP per MIDI 1.0 increment.
    Relative(f64),
}

impl ParameterNumber {
    pub fn value_14bit(&self) -> Option<u16>;
    // RPN 0: (semitones, cents).
    pub fn pitch_bend_sensitivity(&self) -> Option<(u8, u8)>;
    pub fn midi1_control_changes(&self) -> ([(u8, u8); 4], usize);
}

pub mod rpn {
    pub const PITCH_BEND_SENSITIVITY: u16 = 0x0000;
    pub const FINE_TUNING: u16 = 0x0001;
    pub const COARSE_TUNING: u16 = 0x0002;
    pub const MPE_CONFIGURATION: u16 = 0x0006;
    pub const NULL: u16 = 0x3FFF;
}
```

```rust
fn process_midi(&mut self, input: &[MidiEvent], output: &mut MidiBuffer) {
    for event in input {
        if let MidiEventKind::ParameterNumber(change) = &event.event {
            if let Some((semitones, cents)) = change.pitch_bend_sensitivity() {
                self.pitch_bend_range = semitones as f32 + cents as f32 / 100.0;
            }
        }
    }
}
```

On the way out a `ParameterNumber` becomes its selection and data entry CCs (an increment or decrement for a relative change).

**Bank select:** CC 0 and 32 reach the plugin as `ControlChange` events and are remembered per channel; a following `ProgramChange` carries the bank in `bank` (MSB << 7 | LSB) until the next bank select, as in MIDI 1.0. A program change with a bank goes out as CC 0, CC 32 and the program change. So a plugin that passes on both the CCs and the program change selects the bank twice; it passes the program change on with `bank: None` (as the midi-transform example does) or drops the CCs.

### CC Utilities

**Constants:**

```rust
pub mod cc {
    pub const BANK_SELECT_MSB: u8 = 0;
    pub const MOD_WHEEL: u8 = 1;
    pub const VOLUME: u8 = 7;
    pub const PAN: u8 = 10;
    pub const EXPRESSION: u8 = 11;
    pub const BANK_SELECT_LSB: u8 = 32;
    pub const SUSTAIN_PEDAL: u8 = 64;
    pub const DATA_ENTRY_MSB: u8 = 6;
    pub const DATA_ENTRY_LSB: u8 = 38;
    pub const NRPN_LSB: u8 = 98;
    pub const NRPN_MSB: u8 = 99;
    pub const RPN_LSB: u8 = 100;
    pub const RPN_MSB: u8 = 101;
}
```

**ControlChange Methods:**

```rust
impl ControlChange {
    pub fn is_bank_select(&self) -> bool;
    pub fn is_14bit_msb(&self) -> bool;
    pub fn is_14bit_lsb(&self) -> bool;
    pub fn lsb_pair(&self) -> Option<u8>;
    pub fn msb_pair(&self) -> Option<u8>;
    pub fn is_rpn_nrpn_related(&self) -> bool;
    pub fn is_sustain_pedal(&self) -> bool;
}
```

**14-bit CC Helpers:**

```rust
// 0.0 to 1.0, scaled as MIDI 2.0 does.
let combined = combine_14bit_cc(msb_value, lsb_value);
let (msb, lsb) = split_14bit_cc(combined);

// 0 to 16383.
let combined = combine_14bit_raw(msb, lsb);
let (msb, lsb) = split_14bit_raw(combined);
```

### VST3 Event Mapping

| Beamer Type | VST3 Event ID | Direction |
|------------|---------------|-----------|
| NoteOn | 0 | In/Out |
| NoteOff | 1 | In/Out |
| SysEx | 2 | In/Out |
| PolyPressure | 3 | In/Out |
| NoteExpressionValue | 4 | In/Out |
| NoteExpressionText | 5 | In/Out |
| ChordInfo | 6 | In only |
| ScaleInfo | 7 | In only |
| NoteExpressionInt | 8 | In/Out |
| ControlChange | 65535 (CC 0-127) | In/Out |
| ChannelPressure | 65535 (CC 128) | In/Out |
| PitchBend | 65535 (CC 129) | In/Out |
| ProgramChange | 65535 (CC 130), after CC 0 and 32 for a bank | In/Out |
| ParameterNumber | 65535 (its CCs, see [RPN and NRPN](#rpn-and-nrpn)) | In (assembled)/Out |

A `NoteExpressionText` goes to the host as a UTF-16 copy of its text, which
the wrapper keeps in a pool allocated with it until the next process call.
The pool holds 64 texts of the longest kind (`MAX_EXPRESSION_TEXT_SIZE`
bytes) per block; a text that does not fit into what is left of it is
dropped with its event, never cut; the drop is logged as a warning. Audio
Units have no per-note text message: a plugin gets none from them and one
it sends is dropped.

---

## Format Notes

Both formats share the same core traits (`Model`, `Processor`, `Parameters`), so one codebase targets both. The `#[beamer::export]` macro generates the entry points for every format enabled through Cargo features (`au`, `vst3`). Building, bundle layouts, installing and testing are covered in [BUILDING.md](BUILDING.md), the design of both wrappers in [ARCHITECTURE.md](../ARCHITECTURE.md#format-specific-implementation-details).

### Audio Unit

Audio Units are supported through the `beamer-au` crate: on macOS as AUv2 (`.component`) and AUv3 (`.appex`), on iOS as AUv3 inside the plugin's own app (see [The app on iOS](BUILDING.md#the-app-on-ios)).

#### AU Component Types

The `category` key in `Config.toml` determines the AU component type, together with `midi.input` for an effect. Hosts send MIDI only to the component types that take it. The type is part of the bundle:

| Category | AU Component Type | Use For |
|----------|-------------------|---------|
| `"effect"` | `aufx` | EQ, compressor, reverb |
| `"effect"` with `midi.input = true` | `aumf` | Effects played from MIDI, such as vocoders and gates |
| `"midi_effect"` | `aumi` | Arpeggiator, harmonizer, MIDI effects |
| `"instrument"` | `aumu` | Synths, samplers, drum machines |
| `"generator"` | `augn` | Test tones, noise generators |

Logic lists an `aumf` in the instrument slot of a software instrument track, under AU MIDI-controlled Effects. The track's MIDI plays it and the Side Chain menu in the plugin header feeds its main input. In an audio effect slot it runs as a plain effect, without MIDI.

#### MIDI Input

An Audio Unit with MIDI input reports its MIDI protocol (`midi.protocol` in `Config.toml`): the AUv2 through `kAudioUnitProperty_AudioUnitMIDIProtocol`, the AUv3 through `AudioUnitMIDIProtocol`. A host that asks sends MIDI as event lists of Universal MIDI Packets (UMP) in that protocol, translating what it has: the AUv2 gets them through `MusicDeviceMIDIEventList`, the AUv3 as render events (Apple's framework then hands it all MIDI as event lists, also from hosts that schedule MIDI 1.0 bytes). A host that does not ask uses the MIDI 1.0 calls (`MusicDeviceMIDIEvent`, `MusicDeviceSysEx`), which stay.

- **Messages:** MIDI 1.0 and MIDI 2.0 channel voice messages become events at their resolution, SysEx7 is put together (see [SysEx Handling](#sysex-handling)). Utility and system messages (clock, start, stop and the like), SysEx8, flex data and stream messages have no events and are skipped, as are the system messages of the MIDI 1.0 calls (VST3 has no such events either; transport comes from the host's transport). A packet cut short inside a message ends there.
- **Time:** a packet plays at its render event's sample time plus the packet's time stamp, the AUv2 at `inOffsetSampleFrame` plus the time stamp. A time stamp that would put a packet past the buffer is not a sample offset: the event's time is taken alone.
- **Groups:** the 16 UMP groups are merged; the group shows in the note ID (`note_id`).
- **MIDI 2.0 messages:** a note-on keeps its 16-bit velocity (a note-on with velocity 0 has the smallest velocity, 1 / 65535, as it is a note-on in MIDI 2.0) and its pitch 7.9 attribute as `tuning`; controllers, pitch bend and pressure keep their 32 bits; a program change brings its bank; registered and assignable controllers (also relative ones) are `ParameterNumber` events; per-note controllers and per-note pitch bend are note expressions (see [Note Expression](#note-expression-mpe)). Per-note management has no event.

A bypassed Audio Unit reads its MIDI input as when it processes, so a SysEx message or an RPN sequence that spans the bypass stays whole; a bypassed MIDI effect passes the events on (see [MIDI Output](#midi-output)). A plugin with a bypass parameter is bypassed through that parameter, so it processes and passes MIDI on itself.

#### MIDI Output

An Audio Unit sends the MIDI a plugin writes in the form the host takes, in the host's protocol, whatever `midi.protocol` says:

- **AUv2:** a host that set an event list callback (`kAudioUnitProperty_MIDIOutputEventListCallback`) gets event lists, in the protocol it set with `kAudioUnitProperty_HostMIDIProtocol` (MIDI 1.0 without one); the packets of a render call carry their sample offsets as time stamps. A host that set the legacy callback gets MIDI 1.0 bytes. AudioToolbox refuses the legacy callback (-4) to a host that set `HostMIDIProtocol` first, for every Audio Unit.
- **AUv3:** a host that set `hostMIDIProtocol` gets event lists in it through `MIDIOutputEventListBlock`, one list per sample offset at its sample time. A host that set none gets MIDI 1.0 bytes through `MIDIOutputEventBlock`; through the system's bridge for v2 hosts an AUv3 sees both blocks either way, so the protocol tells them apart. Out of process the system passes an AUv3's MIDI output through a buffer of its own per render call (128 entries by default): measured on macOS 26, long SysEx output can arrive cut (legacy, at about 1 KB) or not at all (event lists, beyond about 2,000 bytes), with results that varied between runs.

MIDI 1.0 output is the MIDI 1.0 messages of the events: a `ParameterNumber` becomes its CC sequence, a program change with a bank goes after bank select; note expressions, note tuning and the bits past 7 or 14 have no MIDI 1.0 form. MIDI 2.0 output keeps the resolution: a note's `tuning` goes out as its pitch 7.9 attribute, a `ParameterNumber` as a registered or assignable controller, a note expression of a note whose ID `note_id` made as its per-note message. SysEx goes out as SysEx7 packets. Every message is on group 0.

#### FourCC Codes

The `manufacturer_code` and `plugin_code` keys in `Config.toml` are the 4-character FourCC identifiers of the Audio Unit:

- `manufacturer_code`: Use your company/product abbreviation (4 ASCII chars)
- `plugin_code`: Unique identifier for this specific plugin (4 ASCII chars)
- Avoid conflicts: Check [Apple's registry](https://developer.apple.com/library/archive/documentation/General/Conceptual/ExtensibilityPG/AudioUnit.html)
- Use lowercase for effects, MixedCase for instruments (convention)

#### Multi-Output Instruments

An instrument with several output buses (like the drum-synth example) shows up in Logic's instrument menu with a multi-output variant of its own bus count and width; the **+** of the instrument's channel strip adds a strip for each further output. Such an instrument or generator reports no channel capabilities in AU and its buses list no channel layouts: hosts see the buses of its default layout, the first in `LAYOUTS`. Other entries of `LAYOUTS` are not announced to hosts; a host reaches them only by setting a bus format itself. With channel capabilities Logic offers 25 outputs for an AUv3 with several and fails to load it.

### VST3

VST3 plugins are built through the `beamer-vst3` crate. With the `vst3` feature enabled, the macro generates the platform entry points: `GetPluginFactory`, plus `bundleEntry`/`bundleExit` on macOS and `InitDll`/`ExitDll` on Windows.

#### Component ID

The VST3 component UUID is derived from `manufacturer_code` and `plugin_code`:

```
FNV-1a-128("beamer-vst3-uid" + manufacturer_code + plugin_code)
```

The same codes always produce the same UUID, so no manual UUID is needed. To keep the ID of an already shipped plugin, set it in `Config.toml`:

```toml
[vst3]
id = "12345678-9ABC-DEF0-1234-567890ABCDEF"
```

The format is `XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX` (36 characters with dashes). `cargo xtask generate-uuid` prints a new one.

#### VST3 Subcategories

VST3 subcategories are derived from `Config.toml`:

```toml
# category = "effect" with subcategories = ["dynamics"] becomes "Fx|Dynamics"
name = "My Compressor"
category = "effect"
subcategories = ["dynamics"]
manufacturer_code = "Myco"
plugin_code = "comp"

# category = "instrument" with subcategories = ["synth"] becomes "Instrument|Synth"
name = "My Synth"
category = "instrument"
subcategories = ["synth"]
manufacturer_code = "Myco"
plugin_code = "synt"
```

A `midi_effect` becomes `"Fx|Instrument"`: VST3 has no MIDI effects, so it is an effect that may be loaded as an instrument too. Hosts that take MIDI effects as effects (Reaper) offer it as one. Cubase and Studio One take no MIDI insert from another vendor; there it goes on an instrument track of its own. The track of the instrument it plays takes its MIDI output as input (MIDI Input in the track's routing, with monitoring on).

Common subcategories: `"dynamics"`, `"eq"`, `"filter"`, `"delay"`, `"reverb"`, `"modulation"`, `"distortion"`, `"synth"` and `"sampler"`.
