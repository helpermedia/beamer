# Examples

Working Audio Unit and VST plugins built with Beamer. Each one builds as AUv2, AUv3 and VST3 and demonstrates a set of framework features.

**For a comprehensive feature coverage matrix and roadmap for future examples, see [docs/EXAMPLE_COVERAGE.md](../docs/EXAMPLE_COVERAGE.md).**

## Editors

Six of the examples have a web UI as their editor:

| Example | Editor built with |
|---------|-------------------|
| [Compressor](#compressor) | React, Vite and Tailwind |
| [Delay](#delay) | Plain HTML, CSS and JavaScript, without a build step |
| [Drum Synth](#drum-synth) | Svelte, Vite and Tailwind |
| [MIDI Transform](#midi-transform) | React, Vite and Tailwind |
| [Tuner](#tuner) | Svelte, Vite and Tailwind |
| [WebView Demo](#webview-demo) | React, Vite and Tailwind |

Gain, Equalizer and Synthesizer have none: hosts show their parameters in a generic view of their own.

## Running Examples

A format flag is required: `--auv2`, `--auv3` or `--vst3`.

```bash
cargo xtask bundle <example> --auv2 --release --install
cargo xtask bundle <example> --vst3 --release --install
cargo xtask bundle <example> --auv2 --vst3 --release    # Multiple formats at once
```

The tuner also builds as an iOS app of its own, for the simulator (see [The app on iOS](../docs/BUILDING.md#the-app-on-ios)):

```bash
cargo xtask bundle tuner --ios-simulator --install
```

See [docs/BUILDING.md](../docs/BUILDING.md) for prerequisites, all options and testing.

The examples turn on the `allocation-check` feature: a debug build logs any memory that `process()` allocates or frees (see [Allocation Check](../docs/REFERENCE.md#allocation-check)). The gain example has a test of it.

## Available Examples

### [Gain](gain/)

Simple gain effect for stereo and mono tracks with minimal complexity.

**Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Gain** | Volume adjustment from -60 dB to +12 dB (boost). 0 dB = no change. |

**Demonstrates:**
- `Model` and `Processor` lifecycle via `prepare()`
- `#[beamer::model]` with declarative attributes
- `()` setup for plugins without sample-rate-dependent state
- `Model::LAYOUTS` with a stereo and a mono layout
- `FloatParameter` with dB scaling
- Generic f32/f64 processing via `Sample` trait

---

### [Compressor](compressor/)

Feed-forward compressor with soft/hard knee, lookahead, sidechain input and an editor in React.

**Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Threshold** | Level at which compression begins (-60 to 0 dB). Uses logarithmic mapping for finer control near 0 dB. |
| **Ratio** | Compression intensity. 2:1 (gentle) through 20:1 (near-limiting). |
| **Attack** | How fast compression engages (0.1-200 ms). Slower preserves transients. |
| **Release** | How fast compression releases (10-2000 ms). Faster = punchier, slower = smoother. |
| **Soft Knee** | Toggle between a soft knee (a gradual onset, 6 dB wide and centered on the threshold) and a hard knee (abrupt). |
| **Lookahead** | Delays the audio (0-10 ms) so that compression starts before a peak arrives. It is the plugin's latency, which the host compensates. |
| **Auto Makeup** | Automatically compensate for volume reduction from compression. |
| **Makeup Gain** | Manual output boost (0-24 dB), added to the auto makeup when that is on. |
| **Sidechain** | Use external sidechain input for detection instead of main input, once the host has switched the sidechain bus on. |

**Typical Settings:**
- **Transparent leveling**: Low ratio (2:1), slow attack (50ms), medium release (200ms), soft knee
- **Punchy drums**: 4:1 ratio, fast attack (5ms), fast release (50ms), hard knee
- **Vocal control**: 4:1-8:1 ratio, medium attack (20ms), medium release (150ms), soft knee
- **Sidechain ducking**: Enable sidechain, route kick to sidechain input, high ratio, fast attack/release

**Editor:**

<p><img src="../docs/screenshots/compressor.png" alt="The editor of Compressor" width="760"></p>

A bar with the plugin's name and the Beamer logo, then the transfer curve: threshold, knee, ratio and makeup from the parameters, the area the compressor turns down in blue, the level the detector keys on as a bar along the input axis and as a dot on the curve. Beside it a gain reduction meter, then dials, buttons and switches for every parameter but the bypass, which the host's own bypass sets. Below them the choice of an internal or external sidechain and the latency of the lookahead in samples. The curve's input axis says which of the two the compressor hears. The displays dim while the plugin is bypassed. The editor scales with its window, side by side in a wide one and the displays above the controls in a tall one. It has the look of the Beamer brand (ink, paper and one blue, the font Inter, embedded from fontsource with no request to the internet). Built with React, Vite and Tailwind.

**Demonstrates:**
- A tuple setup `(SampleRate, MaxBufferSize, MainInputChannels, ActiveBuses)`: the sample rate for the envelope coefficients, the channels and block size for the bypass handler and the active buses
- `BypassHandler` with `CrossfadeCurve::Linear` for click-free bypass, its dry signal delayed by the lookahead and a warm-up (lookahead plus three attack times) after a bypass
- `latency_samples()` that follows a parameter at runtime
- `set_active()` for resetting envelope and lookahead on activation
- `kind = "db_log"` for logarithmic-feel threshold control
- Linear parameter smoothing (`smoothing = "linear:50.0"`)
- `EnumParameter` for discrete ratio values
- A sidechain input (`BusInfo::aux()`) that stays off until the host switches it on, read from `ActiveBuses` in `prepare()`
- `Model::LAYOUTS` with mono and stereo main buses and sidechains
- dB-domain envelope processing
- Two value senders from the audio thread: the meters (held peaks that fall by 20 dB a second, sent with every block until they rest, so that the editor lets them fall on its own when the host stops calling the plugin) and the status (sample rate, whether the detector keys on the sidechain), whose first value `prepare()` sets
- An editor that works out from the parameters what it can (the transfer curve, the latency in samples), so it follows a dial at once, also while the host does not run the processor
- The packages for web UIs: `beamer-controls` for the dials (vertical drag, wheel, keys, Cmd/Ctrl-click or Option/Alt-click to reset, double click to type a value), the text fields, the switches, the radio groups and the falling levels of the meters, `beamer-react` components for them and hooks for the parameters and sender values, used from the bun workspace
- Enum choices from the parameter (`valueTexts`) as buttons for the ratio, from which the editor also reads the ratio for its curve

---

### [Equalizer](equalizer/)

3-band parametric EQ with peak (bell) filters.

**Parameters:**

| Group | Parameter | Description |
|-------|-----------|-------------|
| **Low** | Frequency | Center frequency (20-2000 Hz) |
| | Gain | Boost/cut (-12 to +12 dB) |
| | Width | Bandwidth (0.1-10.0, higher = wider = more audible) |
| **Mid** | Frequency | Center frequency (200-8000 Hz) |
| | Gain | Boost/cut (-12 to +12 dB) |
| | Width | Bandwidth (0.1-10.0, higher = wider = more audible) |
| **High** | Frequency | Center frequency (2000-20000 Hz) |
| | Gain | Boost/cut (-12 to +12 dB) |
| | Width | Bandwidth (0.1-10.0, higher = wider = more audible) |

**Typical Settings:**
- **Presence boost**: Mid frequency 3000 Hz, gain +3 dB, width 1.0
- **Warmth**: Low frequency 200 Hz, gain +2 dB, width 2.0
- **Air**: High frequency 12000 Hz, gain +4 dB, width 3.0
- **Mud cut**: Mid frequency 300 Hz, gain -4 dB, width 0.5

**Demonstrates:**
- `FloatParameter` with Hz scaling via `kind = "hz"` (LogMapper + frequency formatter)
- `FloatParameter` with dB scaling via `kind = "db"`
- Flat parameter groups via `group = "..."` attribute
- `Model::LAYOUTS` with a stereo and a mono layout, the filter state sized from `MainOutputChannels`
- Biquad peak filters using standard bilinear transform
- Width parameter (inverted Q: higher = wider = more audible)
- Generic f32/f64 processing via `Sample` trait

---

### [Delay](delay/)

Tempo-synced delay for stereo and mono tracks with ping-pong mode, factory presets and an editor in plain HTML and JavaScript.

**Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Sync Mode** | How delay time is determined. "Free" uses manual time; note values (1/4, 1/8, 1/16, 1/32) lock to DAW tempo. |
| **Stereo Mode** | "Stereo" delays both channels equally. "Ping-Pong" bounces echoes between left and right for a wider sound. |
| **Time** | Delay time in milliseconds (1-2000ms). Only active when Sync Mode is "Free". A new time glides in like tape. |
| **Feedback** | Controls how many repeats you hear. 0% = single echo, higher = more repeats, 100% = repeats that hold. |
| **Mix** | Blend between dry (original) and wet (delayed) signal. 0% = no effect, 100% = only echoes. |

**Factory Presets:**
- **Slapback**: Quick 80ms echo for doubling effect
- **Eighth Note**: Tempo-synced 1/8 note delay with moderate feedback
- **Ping Pong**: Quarter note bouncing between channels
- **Ambient**: Long 750ms delay with high feedback for textures

**Editor:**

<p><img src="../docs/screenshots/delay.png" alt="The editor of Delay" width="600"></p>

A line with the plugin's name and the Beamer logo, then the delay time in effect and where it comes from (free or a note value at the host's tempo), the echoes of a short sound over time (fading by the feedback, alternating sides in ping-pong mode), buttons for the sync and stereo modes and dials for time, feedback and mix. The files in `webview/` are embedded as they are: no package manager, no build step.

**Demonstrates:**
- A `(SampleRate, MainOutputChannels)` setup: the sample rate for the delay lines, the output channels for the editor
- `set_active()` for clearing delay buffers on reset
- `EnumParameter` for sync mode and stereo mode
- Tempo sync using `ProcessContext.samples_per_beat()`
- Declarative parameter smoothing with `smoothing = "exp:5.0"`
- A standalone `Smoother` that glides the delay time, read between samples, so that a new time bends the pitch instead of clicking
- A limiter in the feedback loop: the repeats never grow, at 100% feedback they hold
- Ring buffer delay line implementation
- A tail via `tail_samples()` that follows the feedback and the time, infinite (`u32::MAX`) at 100%
- Factory presets in code that set only some parameters
- `Model::LAYOUTS` with stereo, mono and mono to stereo layouts (a mono input feeds both delay lines)
- A web UI in plain HTML, CSS and JavaScript modules, working on `__BEAMER__` directly
- A `WebViewValueSender` that sends the host's tempo from the audio thread only when it changes
- Dials with drag, fine drag, wheel, arrow keys, reset on Cmd/Ctrl-click or Option/Alt-click and values typed after a double click (`_beamer/parameterTextToNormalized`)
- Buttons for the choices of an enum parameter, named by its `valueTexts`

---

### [Tuner](tuner/)

Chromatic tuner from A0 to C8 with an editor in Svelte: a needle on an arc, a strobe band and a reference pitch to set.

**Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Reference** | The pitch of A4 the notes are named by, 400 to 480 Hz in steps of 0.1 Hz: 415 Hz for baroque pitch, 440 Hz the standard, up to 446 Hz in orchestras |
| **Mute** | Silences the output while tuning, as a pedal tuner does. The input is still measured |

**Editor:**

<p><img src="../docs/screenshots/tuner.png" alt="The editor of Tuner" width="520"></p>

A bar with the plugin's name and the Beamer logo, then the display: a needle on an arc from −50 to +50 cents, the nearest note under it with its octave (A4 is 440 Hz, `midi.middle_c = "C4"`), the frequency and the cents beside the note. Under them a strobe band whose stripes drift right when sharp, left when flat and stand still in tune, then the input level. Within 2 cents the needle, the note and the stripes turn blue. When the note stops the last one stays dimmed for 1.5 seconds, then the display rests and names the reference. Below the display a dial for the reference with its value to type (the arrow keys move it 0.1 Hz) and the mute switch. The editor scales with its window and has the look of the Beamer brand. A tall window, such as a phone held upright, gets an upright layout: the display fills the window, with a larger note and the cents under it. A strip below holds a larger dial for a finger. Built with Svelte, Vite and Tailwind.

**As an iOS app:** the editor is the app's screen and the microphone its input. The tuner's `Config.toml` sets the three settings of the app in its `[app]` table: the reason it asks for the microphone (`microphone_usage`), no audio output since it only listens (`audio_output = false`) and a screen that stays on while a player looks at it between notes (`keeps_screen_on = true`). With no output there is nothing to mute, so the editor leaves out the mute switch in its own app (`__BEAMER__.isApp`). A host on iOS loads the tuner from the app's extension, with the switch.

<p><img src="../docs/screenshots/tuner-upright.png" alt="Tuner as an iOS app, held upright" width="260"></p>

**Demonstrates:**
- Analysis on the audio thread: a pitch detector (the McLeod Pitch Method on a decimated copy of the input, then measured at the full rate), at most one analysis per block whatever its size, about 0.1 to 0.2 ms from 22.05 to 384 kHz, every buffer made in `prepare()`, so `process()` allocates nothing (the allocation check covers it)
- Work done only while someone looks: the detector analyzes only while the editor is open (`events.is_editor_open()`); the cheap filtering runs always, so a reopened editor shows a pitch at once
- A value sender with a measurement (frequency, clarity, level), from which the editor works out the note and the cents with the reference, so it follows the reference dial at once, also while the host does not call the plugin
- A parameter only the editor reads: the reference, saved with the project and shown in the host's generic view
- A parameter with a step (`step = 0.1`): every value snaps to it and shows its decimals ("442.5 Hz"), while hosts see it as continuous, as `kind = "hz"` maps by log. The dial's arrow keys move it one step at a time, which the plugin works out (`_beamer/parameterStepToNormalized`)
- A mute that ramps over 10 ms (a standalone `Smoother`), so switching it never clicks
- `subcategories = ["tools"]` and `midi.middle_c = "C4"` in `Config.toml`
- A layout chosen by the window's shape, `max-aspect-ratio: 5/8` in CSS and Svelte's `MediaQuery` in the markup, so a tall window in a host gets the upright layout too. Both layouts draw the display from one description of where its parts are
- The plugin's own app on iOS: the three settings of the `[app]` table and a web UI that asks `isApp` what is around it
- `Model::LAYOUTS` with a stereo and a mono layout: the detector hears the mean of the channels
- Tests of the detector from A0 to C8 at 22.05 to 384 kHz (within 0.1 cent for sines), against noise and samples that are no number, of the plugin (block sizes, the mute, the editor) and of the page's tuning logic with bun
- The packages for web UIs: `beamer-svelte`'s `Dial` and `Switch` for the reference and the mute, its text field for the typed reference, `beamer-controls` for the falling input level, used from the bun workspace

---

### [Synthesizer](synthesizer/)

8-voice polyphonic synthesizer with expressive MIDI controls and parameter groups.

**Parameters** (organized in groups):

| Group | Parameter | Description |
|-------|-----------|-------------|
| **Oscillator** | Waveform | Oscillator shape: Sine, Saw, Square or Triangle |
| **Envelope** | Attack | Envelope attack time (1-2000ms) |
| | Decay | Envelope decay time (1-2000ms) |
| | Sustain | Envelope sustain level (0-100%) |
| | Release | Envelope release time (1-5000ms) |
| **Filter** | Cutoff | Lowpass filter cutoff frequency (20-20000Hz, smoothed) |
| | Resonance | Filter resonance amount (0-95%, smoothed) |
| **Global** | Transpose | Pitch transpose (±2 octaves, -24 to +24 semitones) |
| | Gain | Master output level (-60 to +6 dB) |

**MIDI Controls:**
- **Pitch Bend** - ±2 semitones (standard range)
- **Mod Wheel (CC1)** - Controls both vibrato depth AND filter brightness (additive modulation)
- **Polyphonic Aftertouch** - Per-note vibrato control (requires poly aftertouch keyboard)
- **Channel Aftertouch** - Global vibrato control for all notes

**Expressive Performance:**
- **Vibrato depth**: Base controlled by mod wheel, enhanced by aftertouch (pressure)
- **Combined control**: Mod wheel + pressure = up to 2x vibrato depth (±2 semitones max)
- **Priority logic**: Polyphonic aftertouch overrides channel aftertouch per-note
- **Filter modulation**: Mod wheel opens cutoff by up to +8000 Hz for brightness

**Factory Presets:**
- **Init**: The declared defaults
- **Soft Pad**: Triangle wave, slow attack (600ms), high sustain, long release (1500ms)
- **Pluck**: Saw wave, instant attack, short decay, no sustain, resonant filter
- **Sub Bass**: Sine wave, fast attack, low cutoff (400Hz), transpose -12
- **Square Lead**: Square wave, high cutoff, add expression via mod wheel + aftertouch

Each preset starts from the defaults with `reset_parameters()`, so it sounds the same whatever was loaded before.

**Why MidiCcConfig?** VST3 doesn't pass pitch bend and CC messages directly to plugins. Instead, DAWs use `IMidiMapping` to convert them to parameter changes. `MidiCcConfig` tells the framework which controllers to enable - it creates hidden parameters that receive these values and converts them back to MIDI events for your plugin. No manual state management needed!

**Demonstrates:**
- `SampleRate` setup for sample-rate-dependent filter calculations
- `IntParameter` for transpose (±2 octaves in semitones)
- Flat parameter groups (`group = "..."`) for organizing automation lanes
- `MidiCcConfig` for pitch bend/mod wheel via IMidiMapping (framework manages state)
- Polyphonic aftertouch (PolyPressure) for per-note vibrato
- Channel aftertouch (ChannelPressure) for global vibrato
- Mod wheel controlling multiple parameters (vibrato + filter)
- Sample-accurate MIDI event processing
- Voice allocation with oldest-note stealing
- ADSR envelope generator
- One-pole lowpass filter with resonance
- Parameter smoothing (exponential for filter cutoff/resonance)
- Factory presets that start from the defaults (`reset_parameters()`)
- Generic f32/f64 processing

---

### [Drum Synth](drum-synth/)

MIDI-triggered drum synthesizer with an editor in Svelte. It is a stereo instrument: by default every drum plays through the main output (Output 1), mixed. Like commercial drum instruments, it can send each drum to an output of its own for independent mixing in the DAW.

**Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Kick**, **Snare**, **Hi-Hat**, **Crash** | The level of each drum (-60 to +6 dB) |
| **Kick Pan**, **Snare Pan**, **Hi-Hat Pan**, **Crash Pan** | Where each drum sits in the stereo picture (L 100 to R 100): kick and snare in the middle, the hi-hat at R 30 and the crash at L 30 to start with, as the audience sees a drummer at a right-handed kit |
| **Kick Output**, **Snare Output**, **Hi-Hat Output**, **Crash Output** | The output each drum plays through: Output 1 (the default) to Output 4 |

**MIDI Note Mapping (GM Standard):**

| MIDI Note | Drum |
|-----------|------|
| 36 (C1) | Kick |
| 38 (D1) | Snare |
| 42 (F#1) | Hi-Hat |
| 49 (C#2) | Crash |

**Outputs:** four stereo outputs, Output 1 to Output 4, enough to give each drum one of its own. Output 1 is the main output; the three others start off: turn one on in the host (Logic: the Multi Output version of the plugin and the + on its channel strip; Cubase: the outputs in the VST Instruments rack; Reaper: the plugin's pin connector) and send a drum there. A drum sent to an output the host does not use is not heard. Each drum keeps its pan on any output.

**Editor:**

<p><img src="../docs/screenshots/drum-synth.png" alt="The editor of Drum Synth" width="560"></p>

A bar with the plugin's name, two tabs and the Beamer logo. **Pads** has a big pad per drum, with its name and note, that plays the drum when pressed (or on Space or Enter once focused) and flashes on every hit, as bright as the hit is loud. **Mixer** has a channel strip per drum: its name with a light that flashes on every hit, the balance as a small horizontal slider, a fader for its level on a scale in dB with a meter of the drum beside it, the level as a value to type and a dropdown for the output it plays through, whose list opens over the strip where there is no room below. The tabs follow the ARIA tabs pattern (one tab stop, the arrow keys move between them). The editor remembers the tab it shows in a `State` field saved with the project and opens on Pads in a new one. When the host stops calling the plugin (a power button, an FX switch) the meters fall on their own; the pads and the lights fade on their own anyway. The editor scales with its window and has the look of the Beamer brand. Built with Svelte, Vite and Tailwind, the first example in Svelte.

**Demonstrates:**
- Multi-output auxiliary buses (`LAYOUTS`, `output_bus_info()`, `AuxiliaryBuffers`): a stereo main output and three stereo aux outputs that start off
- `MaxBufferSize` in the setup, so the render buffers fit the host's largest block
- Routing per source with an `EnumParameter` per drum
- A pan parameter per drum (`kind = "pan"`), read by an equal power pan law that places each mono drum in the stereo picture
- A setting of the editor in a `State` field (`#[state]`): the tab it shows, read and set in the web UI with `stateField`
- MIDI input from the `instrument` category, without any setting
- Sample-accurate automation (`sample_accurate_automation` in `Config.toml`), since the routes and the pans are read once per call
- Sample-accurate note triggering from `context.midi_input()` in `process()`
- 16-voice polyphony (4 per drum type) with oldest-note stealing
- Per-drum synthesis algorithms (sine, triangle, noise, metallic oscillators)
- Velocity-sensitive response
- Generic f32/f64 processing
- A stream sender with every hit and a value sender with the held peak of each drum, from the audio thread
- Notes from the web UI: the pads play their drum with `playNote` from beamer-api
- The packages for web UIs: `beamer-controls` for the falling levels of the meters, `beamer-svelte` components for the faders, the balance sliders (`orientation="horizontal"`), the text fields and the selects for the outputs (each bound to its parameter, named after it), a parameter view for the strips' names and the range of each level, the meters and the `State` field read as Svelte stores, used from the bun workspace

---

### [MIDI Transform](midi-transform/)

MIDI effect that transforms notes and CC messages, with an editor in React.

**Note Transform Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Enabled** | Toggle note processing on/off |
| **Mode** | How notes are transformed (see below) |
| **Transpose** | Semitones to shift (-24 to +24), only for Transpose mode |
| **Input Note** | Source note for Remap mode, shown as its name (C3 is 60) |
| **Output Note** | Target note for Remap mode, shown as its name |

**Velocity Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Enabled** | Toggle the velocity curve on/off, independent of note processing |

The **velocity curve** itself is not a parameter but a curve of points, saved with the project: it maps the velocity of each note-on in to out, in one of seven shapes. It starts as a straight line, which changes nothing. Where the curve lowers a note below velocity 1, the note goes out at 1, as a note-on needs a velocity above 0. Release velocities pass unchanged.

**Note Modes:**
- **Through** - Pass notes unchanged
- **Transpose** - Shift all notes by semitones
- **Octave Up/Down** - Shift all notes by one octave
- **Remap Note** - Change one specific note to another (e.g., kick on C1 to D1)
- **Invert** - Mirror pitches around middle C (note 60)

**CC Transform Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Enabled** | Toggle CC processing on/off |
| **Mode** | How CC messages are transformed (see below) |
| **Input CC** | Source CC number for Remap modes (0-127) |
| **Output CC** | Target CC number for Remap modes (0-127) |
| **Scale** | Value scaling (0% to 200%). 100% = no change |

A **Bypass** parameter passes all MIDI through unchanged.

**CC Modes:**
- **Through** - Pass CC messages unchanged
- **Remap CC** - Change CC number (e.g., Mod Wheel to Expression)
- **Scale** - Multiply all CC values
- **Invert** - Flip CC values (0 becomes 127, 127 becomes 0)
- **Remap + Scale** - Remap CC number AND scale value

**Editor:**

<p><img src="../docs/screenshots/midi-transform.png" alt="The editor of MIDI Transform" width="760"></p>

A bar with the plugin's name, two tabs and the Beamer logo. The Notes & CCs tab has a section for notes and one for CCs, each with its power button, its title and its modes. A power button carries a power symbol that is blue while it is on. The title beside it says what it turns on. The note map shows all 128 notes twice, what comes in above and what goes out below, with a line from every C to where it goes out: blue where the settings move it, plus the remapped note in Remap mode. Incoming notes that would leave the MIDI range are dark, as they are filtered out. The notes that pass light up on both keyboards with a line of their own. The CC display draws the values in and out, blue where the mode changes them, with the last CC as a dot. Dials the mode does not use turn gray but still work, so a setting can be made ahead. Small tables show the last note and the last CC as they came in and went out, CCs with their names (1 Mod Wheel, 11 Expression). While the plugin is bypassed the map and the curve turn gray, but the notes and CCs that pass stay lit: they go straight through. When the host stops calling the plugin (a power button, an FX switch) with keys down, the keys go out after a moment, as no note-off can pass. The Velocity tab shows the velocity curve large, with its points to drag: a double click on empty space adds a point (the second press can drag it on), a double click, an Option/Alt click or a Cmd/Ctrl click on a point removes it. The arrow keys move the focused point, Option/Alt+N or + adds one beside it and Delete removes it; a live region says what was added or removed, or why not. Beside it are the curve's power button, a dropdown for its shape (Linear, Monotone, Catmull-Rom, Natural, B-spline, Bezier or Bend, each with an icon drawn from its own maths that shows what sets the shape apart), the values of the point in hand, a reset that keeps the shape and the last note, which also shows as a dot on the curve. Bezier shows the handles of the point in hand, which turn together while aligned (an Option/Alt drag moves one alone). Bend shows a handle in the middle of each segment that bows it up or down. A double click on a handle makes it automatic or straight again. A B-spline draws the faint line through its control points, which it does not run through. The editor remembers its tab with the project, scales with its window and has the look of the Beamer brand. Built with React, Vite and Tailwind.

**Demonstrates:**
- `()` setup: a MIDI transformer needs nothing from the audio setup
- Nested groups with `#[beamer::group]` and `#[nested(group = "...")]`
- `EnumParameter` for discrete choices
- `IntParameter` for note/CC selection, `kind = "note_number"` to show note numbers as names ("C3") and read typed names back, with `midi.middle_c` in `Config.toml` and `noteName()` from beamer-api in the editor
- `BoolParameter` for enable toggles
- `FloatParameter` for value scaling, as a percentage (`kind = "percent"`)
- `State<Curve>` for the velocity curve: a curve of points through beamer-core's `Curve` in all its shapes, with the bends and Bezier handles its points hold, set as a whole by the editor and read on the audio thread without a lock, with the same maths in the editor so that it draws what the processor plays. It sits in a group with the parameter that turns it on, so a `State` and a parameter share a path (`velocity/curve`, `velocity/enabled`)
- A `State` field for the editor's tab, saved with the project
- `process_midi()` for MIDI processing
- MIDI event modification with the `with()` method
- Held-note tracking, so a note-off ends the note its note-on started when the settings change while the note is held
- Sample-accurate automation (`sample_accurate_automation` in `Config.toml`), since the settings apply to each note
- A stream sender from the audio thread with every note and CC as it came in and went out, for an editor that needs all of them (a value sender would keep only the newest)
- An editor that works out the note map and the CC curve from the parameters, with the same rules as the processor, so it follows a dial at once
- The packages for web UIs: `beamer-controls` for the dials, the text fields, the switches, the radio groups and the select of the curve's shape (a select without a parameter: the shape is part of a `State` field), `beamer-react` components for them and hooks for the parameters, used from the bun workspace

---

### [WebView Demo](webview-demo/)

Gain and pan effect with a web-based editor built with React, Vite and Tailwind.

**Parameters:**

| Parameter | Description |
|-----------|-------------|
| **Gain** | Volume adjustment from -60 dB to +12 dB |
| **Pan** | Stereo panning |

**State beyond parameters:**

| State | Description |
|-------|-------------|
| **Pan law** | Constant power or linear, set in the web UI and saved with the project |

**Demonstrates:**
- `#[beamer::handler]` on the model for request/response calls from JavaScript, typed in the page's generated model types
- A `WebViewEvent` field for events from Rust to JavaScript: the editor shows the host's sample rate and follows it
- `__BEAMER__.invoke()` for request/response calls from JS to Rust
- A `State` field: read and set from the web UI with `useStateField`, read on the audio thread with a `HandoverReader`, saved with the plugin state
- `#[beamer::export]` macro embedding `webview/dist/` assets at compile time
- The packages for web UIs: `beamer-controls` for the dials (the handle follows the pointer around the arc, vertical drag elsewhere, wheel, keys, Cmd/Ctrl-click or Option/Alt-click to reset), the text fields and the falling levels of the output meter, `beamer-react` components for them and hooks for the parameters and the `State` field, used from the bun workspace
- A dial drawn in SVG inside beamer-react's `Dial`, which brings its input
- Bipolar arc rendering for the pan dial
- DAW undo grouping: each drag, scroll, key, reset or typed value is one undo step
