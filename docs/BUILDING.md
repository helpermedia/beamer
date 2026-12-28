# Building, Installing and Testing Plugins

Plugins are built with `cargo xtask bundle`. One command builds the
plugin's web assets if it has any, compiles the Rust library, wraps it in
the bundle each plugin format expects and optionally installs it.

| Format | Flag | Platform |
|--------|------|----------|
| AUv2 | `--auv2` | macOS |
| AUv2 as a plugin of its own, to test next to the AUv3 | `--auv2-separate` | macOS |
| AUv3 | `--auv3` | macOS |
| The plugin's own app with its AUv3, for the simulator | `--ios-simulator` | iOS (built on a Mac with Apple Silicon) |
| VST3 | `--vst3` | macOS (Windows in progress) |

xtask is Beamer's build tool. It finds the plugin package by its name in
the workspace it runs in: that of your own project or Beamer's repository
with the examples. It reads `Config.toml` and the optional `webview/`
folder from the folder of the package. The version of the package becomes
the version of the bundle, without a pre-release or build suffix. An Audio
Unit stores it as one number, so for AUv2 and AUv3 the minor and the patch
version can be at most 255.

## Prerequisites

- Rust, installed with [rustup](https://rustup.rs).
- `cargo xtask` is an alias. Beamer's repository has it for the examples. A
  project of your own defines it in its `.cargo/config.toml` (see
  [A Plugin of Your Own](GETTING_STARTED.md#a-plugin-of-your-own)). The path
  in it is relative, so run the commands from the root of the project.
- For plugins with a `webview/package.json`: the JavaScript package manager
  the web project uses. xtask picks bun, pnpm, yarn or npm from the
  lockfile and falls back to bun.

### macOS

- Bundles are built for macOS 14.0 and later, on Apple Silicon and Intel.
  xtask sets that minimum for every binary in a bundle, whatever macOS
  version the build machine runs. For what a web UI can use on that
  minimum, see [Web Features](WEBVIEW.md#web-features).
- The Xcode Command Line Tools (`xcode-select --install`). Rust needs them
  to link. xtask uses clang, ar, install_name_tool and codesign for the
  Audio Unit formats and lipo for universal binaries.
- A Rust toolchain whose LLVM is version 23 or later (`rustc -vV` shows
  it; Rust 1.99.1 has LLVM 23.1). The strip step of older toolchains can
  misalign the string table of a release library, which Apple's linker
  rejects. xtask checks every library it builds and stops with a message
  then.
- For universal binaries, or to build for the other architecture, both
  Apple targets:

  ```bash
  rustup target add x86_64-apple-darwin aarch64-apple-darwin
  ```

### iOS

- Apps are built for iOS and iPadOS 17.0 and later, the releases with the
  WebKit of macOS 14.0, so a web UI can use the same features on both.
- Xcode with the iOS platform installed (Xcode, Settings, Components, or
  `xcodebuild -downloadPlatform iOS`): the SDK to build with and a
  simulator to run on. A Mac with Apple Silicon.
- The Rust target of the simulator:

  ```bash
  rustup target add aarch64-apple-ios-sim
  ```

So far xtask builds for the simulator only. A build for a device needs a
signature from an Apple developer team, which xtask does not make yet.

## Plugin crate requirements

A plugin crate needs a dynamic library target and one feature per format,
because xtask builds it with `--features au` or `--features vst3`:

```toml
[lib]
crate-type = ["cdylib"]

[features]
au = ["beamer/au"]
vst3 = ["beamer/vst3"]

[dependencies]
beamer = { path = "../beamer/crates/beamer" }
```

The crate must keep its default library name: xtask looks for
`lib<package>.dylib`, with hyphens as underscores. A project with several
plugins is a Cargo workspace that lists each crate under `members`, with
the alias for `cargo xtask` in its root.

`Config.toml` sits next to `Cargo.toml` and describes the plugin (see
[Plugin Configuration](REFERENCE.md#plugin-configuration)). A `webview/`
folder with the plugin's web UI is optional.

## Building

```bash
cargo xtask bundle <package> <formats> [options]
```

At least one format flag is required. Formats can be combined:

```bash
cargo xtask bundle gain --auv2 --release
cargo xtask bundle gain --auv3 --release
cargo xtask bundle gain --vst3 --release
cargo xtask bundle gain --auv2 --auv3 --vst3 --release
```

| Option | Effect |
|--------|--------|
| `--release` | Optimized build. The default debug build can be too slow for real-time audio |
| `--arch <arch>` | `native` (default), `universal` (x86_64 and arm64), `arm64` or `x86_64` |
| `--install` | Install the bundles after building (see [Installing](#installing)) |
| `--clean` | Force a rebuild of the plugin and remove its previous bundles first. Normally not needed |
| `--verbose`, `-v` | Show detailed build output |
| `--diagnostics` | Build for testing in a host: the plugin logs what the host does (see [In a DAW](#in-a-daw)). Bundle again without it for a normal build |

Bundles land in `target/release` (or `target/debug`) and have the `name` in
`Config.toml`: `Beamer Gain.component` (AUv2), `Beamer Gain.app` (AUv3) and
`Beamer Gain.vst3`. A character that a file name cannot have becomes a
hyphen, so "Dry/Wet" gives `Dry-Wet.vst3`. The binaries inside have the
same name, or that of the package when the plugin's name has an accent or a
comma in it.

The system knows them by a bundle identifier, `com.<vendor>.<package>` by
default: `com.beamer.gain`. To choose another one, set `bundle_id` in
`Config.toml` (see [Plugin Configuration](REFERENCE.md#plugin-configuration)).
Settle both before the first release: with another identifier macOS takes
the AUv3 for another plugin, with another name a new version installs next
to the old one.

`cargo xtask generate-uuid` prints a new UUID, for plugins that set
`vst3.id` in `Config.toml`.

### Audio Units

For AUv2 and AUv3, xtask generates Objective-C wrapper code for the plugin,
compiles it with clang and signs the bundles ad hoc. An AUv3 is an app that
contains the Audio Unit as an app extension. The component's `Info.plist`
(for an AUv3, the app extension's) registers the Audio Unit under the type,
plugin code and manufacturer code from `Config.toml`, with a tag for the
type and one for each subcategory that has an Audio Unit tag. DAWs sort
plugins by these tags. VST3 bundles need no wrapper and xtask does not
sign them (on Apple Silicon the linker already signs the binary ad hoc).

The generated Objective-C classes are named after the package and these
three codes, so the Audio Units of several plugins can be loaded in one
host process. The AUv2 and the AUv3 each get a library of their own with
only their own classes, so both formats of one plugin can be loaded side
by side too. The plugin crate is therefore compiled once per format that
a bundle command builds.

Ad hoc signatures are enough for local development. Distributing plugins
outside the Mac App Store needs a Developer ID signature and notarization,
which xtask does not do.

### The app on iOS

On iOS an Audio Unit ships inside an app. That app is the plugin as a
product of its own too: `--ios-simulator` builds an app that shows the
plugin's editor as its one screen and runs the plugin between the
microphone and the output, with the AUv3 extension for hosts inside.

```bash
cargo xtask bundle tuner --ios-simulator --install
xcrun simctl launch booted com.beamer.tuner
```

`--install` puts the app on the simulator that is running. Start one
from Xcode first, or with `xcrun simctl boot "iPhone 17"`.

The app creates the plugin in its own process, from the same wrapper
code a host loads from the extension. An instrument or a generator is
heard. An effect
takes the microphone and is not heard unless `app.audio_output = true`
in `Config.toml`, because a microphone next to a speaker feeds back.
`app.microphone_usage` is the reason the system shows when it asks for
the microphone and `app.keeps_screen_on` keeps the screen from sleeping
(see [Plugin Configuration](REFERENCE.md#plugin-configuration)). The app
saves the plugin's state when it leaves the screen and reads it at the
next launch.

To check the extension as a host gets it, the app can load the plugin
from its own extension, in the extension's process:

```bash
xcrun simctl launch booted com.beamer.tuner -BeamerAppLoadsFromExtension YES
```

The plugin's log and the app's own messages (category `app`) are in the
simulator's system log:

```bash
xcrun simctl spawn booted log stream --level debug --predicate 'subsystem == "com.beamer.tuner"'
```

### WebView assets

If the plugin has a `webview/package.json`, xtask first writes the
model's types into `webview/src/model-types.ts` (see
[Model Types](WEBVIEW.md#model-types)). It runs the
test that `#[beamer::export]` adds, which compiles the plugin crate's
tests for the build machine. `cargo xtask model-types <plugin>` does this
step alone. Then xtask runs the package manager's install, the page's
`check` script and its build, before compiling the plugin. The script is
required: it typechecks the page against the model's types, which vite
strips without checking them. An error fails the bundle, unless the editor loads
the page from a dev server. The bundle expects the result in
`webview/dist/index.html`. A plain `webview/index.html` needs no build
step. For a dev server with live reload, see
[Development Server](WEBVIEW.md#development-server).

### Compiler flags

Release builds do not carry the source paths of the machine that built
them. The compiler keeps source paths for panic messages. xtask replaces
their local prefixes with `--remap-path-prefix`: the workspace becomes
`.`, the Cargo home `/cargo`, the standard library sources
`/rustc/<commit>` and other paths in the home directory `~`. Debug builds
keep the full paths. The code xtask compiles with clang for the AU formats
gets the same rules for the workspace and the home directory, in every
build.

C and C++ code that build scripts compile (with the cc crate, or the cmake
crate on top of it) gets the same rules in release builds, as
`-ffile-prefix-map` flags in `CFLAGS_<target>` and `CXXFLAGS_<target>`,
after any value you set for those two variables. The cc crate splits these
variables at whitespace, so a path that contains whitespace keeps its
prefix there. xtask warns about it. The flag needs GCC 8 or clang 10.
With these variables set, the cc crate leaves out its default warning
flags, so release builds compile C code with fewer warnings than debug
builds. MSVC targets get no such flags.

The remap flags are the only flags xtask sets for every crate. It sets
them only for release builds and keeps the flags from
`CARGO_ENCODED_RUSTFLAGS`, or else `RUSTFLAGS`, in front of them.
`rustflags` from Cargo configuration, whether from config files or from
`CARGO_BUILD_RUSTFLAGS` and `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`, do not
apply to release builds. A change of your own flags rebuilds all
dependencies of a release build.

### What xtask produces

AUv2:

```
Beamer Gain.component/
└── Contents/
    ├── Info.plist
    ├── PkgInfo
    ├── MacOS/
    │   ├── Beamer Gain       (component binary built from the wrapper)
    │   └── libgain.dylib     (the plugin's Rust library)
    └── Resources/
```

AUv3:

```
Beamer Gain.app/
└── Contents/
    ├── Info.plist
    ├── PkgInfo
    ├── MacOS/
    │   └── Beamer Gain               (container app)
    ├── Frameworks/
    │   └── Beamer Gain AU.framework/ (the plugin's Rust library)
    ├── PlugIns/
    │   └── Beamer Gain.appex/        (the Audio Unit extension)
    └── Resources/
```

The app on iOS (`--ios-simulator`), in `target/<profile>/ios-simulator/`. An iOS bundle is flat, without `Contents`:

```
Beamer Tuner.app/
├── Info.plist
├── Beamer Tuner                   (the app)
├── Frameworks/
│   └── Beamer Tuner AU.framework/ (the plugin's Rust library)
└── PlugIns/
    └── Beamer Tuner.appex/        (the Audio Unit extension for hosts)
```

VST3:

```
Beamer Gain.vst3/
└── Contents/
    ├── Info.plist
    ├── PkgInfo
    ├── MacOS/
    │   └── Beamer Gain
    └── Resources/
```

## Installing

`--install` copies the bundles to the user's plugin folders, replacing an
earlier install:

| Format | Location |
|--------|----------|
| AUv2 | `~/Library/Audio/Plug-Ins/Components/` |
| AUv3 | `~/Applications/` |
| VST3 | `~/Library/Audio/Plug-Ins/VST3/` |
| The app on iOS | The simulator that is running |

After installing an Audio Unit, xtask stops the system's Audio Unit
registry (`AudioComponentRegistrar`), which then restarts and picks up the
new build. For an AUv3 it also launches the container app once, which
registers the extension. Rescan in your DAW if the plugin does not appear.

## Uninstalling

```bash
cargo xtask uninstall <package> [formats]
```

This removes the bundles that `--install` copied to the plugin folders.
With format flags it removes only those formats; `--auv2` and
`--auv2-separate` both remove both kinds of AUv2. Without one it removes
every format:

```bash
cargo xtask uninstall gain
cargo xtask uninstall gain --auv3
```

A format that is not installed is skipped. xtask looks for the bundles by
the name in `Config.toml`, so uninstall a plugin before you change its name.
Neither `--install` nor `uninstall` touches a bundle of that name with the
identifier of another plugin.
After removing an Audio Unit, xtask restarts the system's Audio Unit
registry, so that hosts stop listing the plugin. The bundles in `target/`
are left alone.

## Testing

### Validators

`auval` ships with macOS. `auval -a` lists the installed Audio Units and
`auval -v` validates one. It takes the component type and the plugin and
manufacturer codes from `Config.toml`:

```bash
auval -v aufx gain Bmer
```

The type is `aufx` for effects, `aumf` for effects with `midi.input = true`
(music effects), `aumu` for instruments, `aumi` for MIDI effects and `augn`
for generators.

The app extension of an AUv3 names a framework with its code
(`AudioComponentBundle` in its `Info.plist`), so `auval` loads the AUv3
into the `auval` process, as it does an AUv2. `-strict` turns warnings
into failures and `-stress 20` adds a multi-threaded stress test over 20
seconds of simulated audio. For an AUv3 instrument loaded this way, the
stress test never finishes: macOS hands the render block an event list in
which a MIDI event points to itself. AUv3 instruments of other vendors
hang the same way, so this is not a bug in the plugin. Effects pass. Run
the stress test of an AUv3 instrument out of process with `-oop`, here
for the drum-synth example:

```bash
auval -strict -stress 20 -v aumu drum Bmer -oop
```

[pluginval](https://github.com/Tracktion/pluginval) validates VST3 plugins
and AUv2 components. Its command-line binary is inside the app bundle (the
example assumes the app is in `/Applications`):

```bash
/Applications/pluginval.app/Contents/MacOS/pluginval --strictness-level 5 --validate ~/Library/Audio/Plug-Ins/VST3/Beamer\ Gain.vst3
```

A VST3 bundle is validated by its path, also straight from `target/`. An
AUv2 has to be installed, because pluginval looks it up in the Audio Unit
registry. Name it by the path of the installed component or by the same
type and codes as for `auval`:

```bash
/Applications/pluginval.app/Contents/MacOS/pluginval --strictness-level 5 --validate "AudioUnit:Effects/aufx,gain,Bmer"
```

The word before the slash is a label that pluginval ignores.

pluginval (as of 1.0.4) does not find an AUv3. While the AUv3 of a plugin
is installed, it does not find the AUv2 with the same codes either: see
"AUv2 and AUv3 side by side" below. Use `auval` to validate an AUv3.

### In a DAW

Install the plugin and rescan in your DAW after each new build. With
`log_level` in `Config.toml`, the plugin's log messages show up in the
macOS system log while the DAW runs it (see
[Logging](REFERENCE.md#logging)):

```bash
cargo xtask log gain
cargo xtask log gain --last 10m
```

The second form shows what was logged in the last 10 minutes instead of
following the log.

Logic keeps a record of each Audio Unit (its buses and channel
configurations) and reads it again only when the plugin's version
changes. After a change to a plugin's buses or layouts without a new
version, quit Logic and remove the record from Logic's preferences: the
key is the component type, plugin code and manufacturer code, such as
`aumu-drum-Bmer`.

```bash
defaults delete com.apple.logic10 aumu-drum-Bmer
```

The system keeps such a record too, per plugin code and version, shared
by the AUv2 and the AUv3: remove it the same way and restart the
registrar.

```bash
defaults delete com.apple.audio.AudioComponentCache "7-'aumu'-'drum'-'Bmer'-0x204"
killall -9 AudioComponentRegistrar
```

The number at the end is the version (0x204 for 0.2.4).

A diagnostics build (`--diagnostics`) logs what the host does with the
plugin, also without `log_level`. Host calls such as prepare, bus
changes and bypass are logged when they happen. Twice per second while
the host renders, a summary line gives the block sizes, the peak level of
each bus, whether the host processed in place, the MIDI it sent and the
values the plugin reports with `context.report_value()` (see
[ProcessContext](REFERENCE.md#processcontext-and-transport)). Separate
lines report clicks, dropouts, samples that are not finite, aux inputs
without input and the last SysEx message as the host sent it, with the
number of messages that were dropped:

```bash
cargo xtask bundle compressor --auv2 --vst3 --install --diagnostics
cargo xtask log compressor
```

```
compressor#1 au prepared: 48000 Hz, f32, max 512 frames, buses in 2, 2; out 2
compressor#1 au 94 blocks of 256, in -12.0 dB, out -19.6 dB, aux in 1 -3.0 dB, in place 2 of 2, host output memory in 94 of 94 blocks, gain reduction dB 6.80 to 7.60 (last 7.20), keyed on sidechain 1.00 to 1.00 (last 1.00)
compressor#1 au host bypass on (bypass parameter)
```

Clicks are found as sudden steps in the signal, which suits a low test
tone (a sine up to about 500 Hz). Music has steps of its own and shows
false clicks. A click in the output with none in the input comes from the
plugin or from switching it. The first block after a pause in the
render calls can show one click in both. The measurements run on the
audio thread, so use a diagnostics build for testing only.

For an Audio Unit, "in place" in the summary describes how the wrapper
passed the channels to the plugin: when the channel counts match it
pulls the input into the host's output buffers, or hands an output
buffer without memory the input's buffer. What the host did shows in
"host output memory in N of M blocks": an output buffer without memory
is the host's request to process in place.

### AUv2 and AUv3 side by side

macOS treats an AUv2 and an AUv3 with the same type, plugin code and
manufacturer code as one plugin. Hosts show only one of them, usually the
AUv3. This is intended: an AUv3 can replace its AUv2 without breaking
existing projects. To test both formats of one plugin, build the AUv2 with
`--auv2-separate` instead of `--auv2`:

```bash
cargo xtask bundle gain --auv2-separate --auv3 --release --install
```

The separate AUv2 is a plugin of its own: "Beamer Gain AUv2", with the
plugin code of `Config.toml` whose last character becomes a 2 (a 3 when it
is a 2 already), so `gain` gives `gai2`. Its bundle is
`Beamer Gain AUv2.component`. It uses the same plugin library as a normal
AUv2. A project or preset saved with it names its own code, so it opens
with the separate AUv2 only, not with the AUv3 or a normal AUv2. Install
one kind of AUv2 at a time: a normal AUv2 next to the AUv3 hides one of
them again.

### Running the tests

```bash
cargo test
cargo clippy
```

### Thread checks

Some tests run a host thread next to the audio thread: they save, load
and query a plugin while another thread renders or processes. Under
ThreadSanitizer they show whether the two threads share anything but
atomics and locks. ThreadSanitizer needs a nightly toolchain with the
sources of the standard library, which the build instruments too:

```bash
rustup toolchain install nightly --component rust-src
RUSTFLAGS="-Zsanitizer=thread" cargo +nightly test -Zbuild-std \
    --target aarch64-apple-darwin --target-dir target/tsan \
    -p beamer-core -p beamer-au -p beamer-vst3 --lib
```

Name the target of the machine that runs the tests (`rustc -vV` shows it
as `host`), for example `x86_64-apple-darwin` on an Intel Mac. Rust offers
ThreadSanitizer for macOS and Linux targets, not for Windows. The separate
target directory keeps the instrumented build apart from the normal one.

## Troubleshooting

- A reinstalled Audio Unit does not appear, or the DAW still loads the old
  build: run `killall -9 AudioComponentRegistrar` and rescan in the DAW.
- `webview build did not produce dist/index.html`: the web project's build
  script must write its output to `webview/dist`.
- `The string table of ... is not 8-byte aligned`: the Rust toolchain is
  too old, see [Prerequisites](#macos). Update it with `rustup update`, or
  set `strip = false` in the release profile.
