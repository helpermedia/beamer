# beamer-au

Audio Unit implementation for the Beamer framework (macOS and iOS).

This crate provides **both AUv2 and AUv3** support (AUv3 only on iOS) through a shared C-ABI bridge. A native Objective-C layer handles Apple runtime compatibility, while all DSP and plugin logic remains in Rust.

## Features

- **Dual format**: AUv2 (`.component`) and AUv3 (`.appex`) from the same codebase
- **Full AU lifecycle**: Allocate/deallocate render resources, parameter tree, state persistence
- **Parameter automation**: Complete integration with host callbacks
- **MIDI support**: MIDI 1.0 input from legacy events and UMP event lists, SysEx input and output
- **Real-time safe**: Zero-allocation render path
- **Auxiliary buses**: Sidechain and multi-bus support, with buses the host switches on and off
- **In-place processing**: The main bus is processed in place and reported to the host as such
- **Factory presets**: The presets of `Model::PRESETS` as the factory presets of the Audio Unit
- **Sample-accurate automation**: Opt-in sub-blocks at scheduled parameter changes
- **WebView editor**: Web-based plugin editors via `beamer-webview`

## Platform Requirements

- **macOS 14.0+**, Apple Silicon and Intel: AUv2 and AUv3
- **iOS and iPadOS 17.0+**: AUv3, in hosts and in the plugin's own app (built for the simulator so far)

## Usage

**Most users should use the [`beamer`](https://crates.io/crates/beamer) crate instead**, which re-exports everything you need.

Use `beamer-au` directly only if you're:
- Implementing a custom Audio Unit wrapper
- Building tooling specific to Audio Units

## Documentation

See the [main repository](https://github.com/helpermedia/beamer) for:
- [Getting Started](https://github.com/helpermedia/beamer/blob/main/docs/GETTING_STARTED.md)
- [API Reference](https://github.com/helpermedia/beamer/blob/main/docs/REFERENCE.md)

## License

MIT
