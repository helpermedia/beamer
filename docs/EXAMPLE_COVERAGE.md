# Beamer Framework - Example Coverage & Testing Roadmap

**Purpose:** This document tracks which framework features are tested by example plugins and provides a roadmap for comprehensive feature coverage. Examples serve as both documentation and integration tests - implementing features in examples helps discover bugs early.

**Last Updated:** 2026-12-07
**Current Examples:** gain, compressor, equalizer, delay, synthesizer, midi-transform, drum-synth, webview-demo, tuner

---

## Feature Coverage Matrix

| Feature Category | Feature | Gain | Compressor | Equalizer | Delay | Synthesizer | MIDI Transform | Drum Synth | WebView Demo | Tuner | Notes |
|-----------------|---------|------|------------|-----------|-------|-------------|----------------|-------|--------------|-------|-------|
| **Parameters** | FloatParameter | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | Core parameter type |
| | IntParameter | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | Transpose (synthesizer), note/CC numbers (midi-transform) |
| | BoolParameter | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ✅ | Enable toggles, bypass, soft knee, the mute (tuner) |
| | EnumParameter | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | Waveform, sync, ratio, the output of each drum |
| | Step (`step = 0.1`, `with_step_size`) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | Snaps every value to the step, shows its decimals, continuous to hosts, arrow keys by whole steps through `_beamer/parameterStepToNormalized` (the tuner's reference) |
| **Smoothing** | Exponential | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | Feedback, mix, cutoff |
| | Linear | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | Attack/release smoothing (compressor), the mute's ramp with a standalone `Smoother` (tuner) |
| **Range Mapping** | LinearMapper | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | Default mapping |
| | PowerMapper | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | Threshold (db_log) |
| | LogMapper | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | Frequency parameters (kind = "hz"): the bands (equalizer), the reference (tuner) |
| | LogOffsetMapper | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| **Organization** | Units (parameter groups) | ❌ | ❌ | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | VST3 units (works in Cubase, see notes) |
| | Nested groups (`#[beamer::group]`, `#[nested]`) | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | Rust code organization only? |
| | Flat groups (group = "...") | ❌ | ❌ | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | Equalizer (3 groups), Synthesizer (4 groups) |
| | Hz Formatter | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | Frequency display via kind = "hz", with the decimals of a step (the tuner's reference, 0.1 Hz) |
| | Note Formatter | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | Note numbers as names ("C3") via kind = "note_number", midi.middle_c in Config.toml |
| | Pan Formatter | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | Stereo position ("L 30", "C", "R 30") via kind = "pan": the pan (WebView Demo), the balance of each drum (drum-synth) |
| | bypass attribute | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | Special bypass parameter marker |
| | Factory Presets | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | Presets in code: sparse (Delay), full with `reset_parameters()` (Synthesizer) |
| | State field (`#[state]`) | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | ❌ | Saved state beyond parameters: read on the audio thread (pan law, the velocity curve), a setting of the editor (the tabs of the drum synth and midi-transform) |
| | `Curve` (points the user places) | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | The velocity curve in a `State<Curve>`, in all seven shapes (linear, monotone, Catmull-Rom, natural, B-spline, Bezier with handles, bend per segment), edited in the editor and read on the audio thread (midi-transform) |
| | Hand-written `Default` (`no_default`) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | Covered by docs (REFERENCE.md) and tests; no example needs it |
| **Processing** | f32 processing | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | All support f32 |
| | f64 processing | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | All support f64 |
| | tail_samples | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | Delay decay, envelope release |
| | latency_samples | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | Lookahead that follows a parameter |
| | set_active | ❌ | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ | Reset state on activation |
| **Bypass** | BypassHandler | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | Split API (begin/finish), delayed by the latency, warm-up |
| | CrossfadeCurve | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | Linear curve |
| | bypass_ramp_samples | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | Reports ramp to host |
| **Buses** | Stereo main | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | Default layout |
| | Mono bus | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ | Mono layouts |
| | Several layouts (`LAYOUTS`) | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ | Mono and stereo, mono to stereo (delay), mono sidechain (compressor) |
| | Wildcard layouts (`Any`, `MATCHED`) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** in examples, covered by tests |
| | Surround and ambisonic sets | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** in examples, covered by tests |
| | Sidechain input (AuxInput) | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | External key |
| | Aux output (AuxOutput) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | 3 stereo aux buses that start off, a drum routed to any output (drum-synth) |
| **Transport** | tempo access | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | Used for tempo sync |
| | is_playing | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | samples_per_beat | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | Delay tempo sync |
| **MIDI - Basic** | NoteOn/NoteOff | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ | Synthesizer voices, drum triggering |
| | PitchBend | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | Synth ±2 semitones |
| | ControlChange (CC) | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | Mod wheel, transform |
| | MidiCcConfig | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | The last values of controllers, from the context |
| | PolyPressure | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | Per-note vibrato, transform |
| | ChannelPressure | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | Global vibrato (synthesizer) |
| | ProgramChange | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| **MIDI - Advanced** | Note Expression | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** (MPE) |
| | Keyswitch Controller | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** (orchestral) |
| | Physical UI Mapping | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** (MPE) |
| | MPE Support | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | MIDI Learn | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | MIDI Mapping | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | SysEx | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | RPN/NRPN (ParameterNumber) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | 14-bit CC | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | MIDI 2.0 | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| | ChordInfo/ScaleInfo | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| **Editor** (macOS and iOS) | `#[beamer::handler]` (methods) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | Bidirectional IPC |
| | WebViewEventQueue | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | Events from Rust to JS; senders made from it (delay, compressor, midi-transform, drum-synth, tuner) |
| | WebViewValueSender | ❌ | ✅ | ❌ | ✅ | ❌ | ❌ | ✅ | ✅ | ✅ | Output meter from the audio thread, host tempo (delay), meters and sidechain status (compressor), a meter per drum (drum-synth), the pitch the detector heard (tuner) |
| | WebViewStreamSender | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | ❌ | Level history from the audio thread, the notes and CCs that pass through (midi-transform), the hits (drum-synth) |
| | is_editor_open | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | Measuring only while the editor is open (WebView Demo), analyzing the pitch only then (tuner) |
| | editor.size | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | Config.toml editor config |
| | editor.background_color | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | Prevents white flash |
| | Embedded assets | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | webview/dist/ via custom URL scheme, plain webview/ (delay) |
| | Parameter sync (JS ↔ Rust) | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | __BEAMER__.parameters, synced at 60 Hz |
| | State in the web UI | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | ❌ | __BEAMER__.state (pan law), `stateField` as a Svelte store (the tab the drum synth's editor shows), `useStateField` in React (midi-transform's tab and velocity curve) |
| | Notes from the web UI | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | The drum synth's pads play their drum with `playNote`, which reaches `midi_input()` |
| | DAW undo grouping | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | beginEdit/endEdit |
| | Plain HTML web UI (no build step) | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | webview/ without package.json |
| | Enum choices (`valueTexts`) | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ❌ | ❌ | Buttons for sync and stereo mode (delay), ratio (compressor), note and CC modes (midi-transform); a dropdown of the outputs, with short names of its own (drum-synth) |
| | Dropdown (`Select`) | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | The shape of midi-transform's velocity curve: a React select without a parameter (the shape is part of a `State` field), an icon in every option; the output of each drum: a Svelte select on its parameter, four on one page, the list opening above the button where there is no room below (drum-synth) |
| | Typed values (`_beamer/parameterTextToNormalized`) | ❌ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ | ✅ | ✅ | Text fields of dials and faders (delay, compressor, midi-transform, drum-synth, tuner, WebView Demo) |
| | Packages for web UIs (`beamer-api`, `beamer-controls`, `beamer-react`) | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | ✅ | From the bun workspace, read from source by Vite; drum-synth and tuner with `beamer-svelte` instead of `beamer-react`, `fallingLevels` of `beamer-controls` for the meters and the tuner's input level |
| | Svelte web UI (`beamer-svelte`) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ✅ | Faders, balance sliders, text fields and selects for the outputs as Svelte components, a parameter view for the strips' names and the levels' ranges, meters and a `State` field as Svelte stores (drum-synth); a dial, a switch, a text field and a parameter view (tuner) |
| | Horizontal slider (`orientation`) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ | The balance of each drum, a lying slider with the thumb at `position` |
| | Layout by the window's shape | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | A portrait layout under `@media (orientation: portrait)` (compressor), an upright one under `max-aspect-ratio: 5/8`, also read with Svelte's `MediaQuery` to pick the components (tuner) |
| | `isApp` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | Leaves out the mute switch in the plugin's own app, which has no audio output (tuner) |
| | `platform` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | **UNTESTED** |
| **iOS App** | `--ios-simulator` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | The app with the plugin's editor as its screen, the microphone as its input and the AUv3 extension for hosts inside (tuner) |
| | `app.microphone_usage` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | The reason the system shows when the app asks for the microphone |
| | `app.audio_output` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | Off: the tuner listens and is never heard, so a speaker next to the microphone does not feed back |
| | `app.keeps_screen_on` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | The screen stays on while a player looks at the tuner between notes |

**Legend:**
- ✅ Tested/Used
- ❌ Not tested
- 🚧 Partially tested

---

## Planned Examples

#### Lookahead Limiter
**Goal:** Test latency reporting and advanced dynamics

**Features to test:**
- ✅ `latency_samples()` - Report lookahead buffer size
- ✅ `BoolParameter` - True peak mode on/off
- ✅ Delay buffer - Lookahead implementation
- ✅ Advanced smoothing - Gain reduction smoothing

**Implementation notes:**
- Brick-wall limiter with configurable lookahead (0-10ms)
- True peak detection option
- Reports latency to host based on lookahead time
- Smooth gain reduction using exponential smoothing

**Files to create:**
- `examples/limiter/src/lib.rs`
- `examples/limiter/Cargo.toml`

---

#### MPE Synthesizer
**Goal:** Test MPE, note expression, physical UI mapping

**Features to test:**
- ✅ Note Expression Controller - Per-note volume, pan, brightness
- ✅ Physical UI Mapping - X-axis to pan, Y-axis to brightness, Pressure to volume
- ✅ MPE Support - `enable_mpe_input_processing`, `set_mpe_input_device_settings`
- ✅ Per-note expression events
- ✅ Multi-dimensional per-note control

**Implementation notes:**
- MPE-capable polyphonic synthesizer
- Supports slide (X), slide (Y), pressure (Z)
- Map physical gestures to timbral parameters
- Each voice responds to its own note expression
- Compatible with ROLI Seaboard, Linnstrument, etc.

**Files to create:**
- `examples/mpe-synthesizer/src/lib.rs`
- `examples/mpe-synthesizer/Cargo.toml`

---

#### Orchestral Sampler
**Goal:** Test keyswitch controller, program change

**Features to test:**
- ✅ Keyswitch Controller - Articulation switching
- ✅ `keyswitch_count()`, `keyswitch_info()`
- ✅ `ProgramChange` - Preset switching
- ✅ Sample playback - Basic sampler functionality

**Implementation notes:**
- Simple sampler with 3-4 articulations (sustain, staccato, pizzicato)
- Keyswitches for articulation selection (C0, C#0, D0)
- Program change support for preset switching
- Basic sample playback (could use sine waves as "samples" for demo)

**Files to create:**
- `examples/orchestral-sampler/src/lib.rs`
- `examples/orchestral-sampler/Cargo.toml`

---

#### MIDI Processor
**Goal:** Test RPN/NRPN, 14-bit CC, MIDI learn, PolyPressure

**Features to test:**
- ✅ `ParameterNumber` - RPN/NRPN changes the wrappers assemble
- ✅ 14-bit CC utilities - High-res parameter control
- ✅ MIDI Learn - `on_midi_learn()`, `on_midi1_learn()`
- ✅ MIDI Mapping - `midi_cc_to_parameter()`, `midi1_assignments()`
- ✅ `PolyPressure` - Per-note aftertouch
- ✅ `ChannelPressure` - Channel aftertouch
- ✅ `SysEx` - Custom device messages

**Implementation notes:**
- MIDI effects processor/utility
- RPN/NRPN tracking and display
- Convert 14-bit CC to parameters
- MIDI learn mode for CC mapping
- Pass-through with optional transformations
- Poly aftertouch to CC conversion

**Files to create:**
- `examples/midi-processor/src/lib.rs`
- `examples/midi-processor/Cargo.toml`

---

#### Multi-Bus Router
**Goal:** Test multiple aux buses with stereo outputs and complex routing

**Features to test:**
- ✅ `AuxOutput` - Multiple output buses (stereo tested in drum-synth)
- ✅ Multiple aux input/output buses
- ✅ Complex bus routing
- ✅ `output_bus_info()` - Custom output configuration

**Implementation notes:**
- Audio router with multiple inputs and outputs
- Route/mix any input to any output
- Demonstrates complex bus configurations with stereo aux buses
- Gain control per route
- **Note:** Stereo aux outputs and routing per source already tested in the drum-synth example

**Files to create:**
- `examples/router/src/lib.rs`
- `examples/router/Cargo.toml`

---

## Notes

- **Bug Discovery:** Implementing examples has helped find bugs in MidiCcConfig and smoothing
- **Real-World Testing:** Examples should reflect actual use cases, not contrived scenarios
- **Keep Simple:** Examples should be minimal while demonstrating features effectively
- **Cross-Reference:** Link examples in REFERENCE.md feature documentation
- **Document Maintenance:** Update coverage matrix after each new example
