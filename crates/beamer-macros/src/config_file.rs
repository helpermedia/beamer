//! Serde structs for Config.toml.

use serde::Deserialize;

/// Plugin configuration from Config.toml.
///
/// A key that is not a field is an error, so that a misspelled key does not
/// leave its setting at the default without a word.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigFile {
    /// Plugin display name.
    pub name: String,
    /// Plugin category: "effect", "instrument", "midi_effect", "generator".
    pub category: String,
    /// 4-character manufacturer code.
    pub manufacturer_code: String,
    /// 4-character plugin code.
    pub plugin_code: String,
    /// Vendor display name.
    pub vendor: Option<String>,
    /// Plugin URL.
    pub url: Option<String>,
    /// Support email.
    pub email: Option<String>,
    /// Subcategory strings (e.g., ["dynamics", "eq"]).
    pub subcategories: Option<Vec<String>>,
    /// Explicit VST3 UUID override (format: "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX").
    pub vst3_id: Option<String>,
    /// Explicit VST3 controller UUID for split component/controller architecture (format: "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX").
    pub vst3_controller_id: Option<String>,
    /// Initial editor size as [width, height] in pixels. Required for a
    /// plugin with a web UI.
    pub editor_size: Option<(u32, u32)>,
    /// Whether the plugin receives MIDI (default: true for instruments and
    /// MIDI effects). An effect with MIDI input is a music effect in AU.
    #[serde(default)]
    pub midi_input: Option<bool>,
    /// Whether the plugin sends MIDI (default: true for MIDI effects).
    #[serde(default)]
    pub midi_output: Option<bool>,
    /// The MIDI protocol an Audio Unit asks the host for: "1.0" (default)
    /// or "2.0". Needs MIDI input.
    #[serde(default)]
    pub midi_protocol: Option<String>,
    /// SysEx bytes one block holds in each direction, counting the F0 and
    /// F7 of each message (default: 16384).
    #[serde(default)]
    pub sysex_bytes_per_block: Option<usize>,
    /// Background color shown while web content loads (hex string, e.g. "#1a1a2e").
    #[serde(default)]
    pub editor_background_color: Option<String>,
    /// Apply host automation at the sample it is meant for (default: false).
    #[serde(default)]
    pub sample_accurate_automation: Option<bool>,
    /// The name of MIDI note 60 in note names: "C3" (default) or "C4".
    #[serde(default)]
    pub middle_c: Option<String>,
    /// How much the plugin logs to the system log: "error", "warn", "info",
    /// "debug" or "trace". Without it the plugin installs no logger.
    #[serde(default)]
    pub log_level: Option<String>,
    /// Why the plugin's own app asks for the microphone, as the system
    /// shows it in its question. For a plugin with an audio input.
    #[serde(default)]
    pub app_microphone_usage: Option<String>,
    /// Whether the plugin is heard in its own app (default: true without an
    /// audio input, false with one, where a microphone next to a speaker
    /// feeds back).
    // The bundler builds the app and reads this. The macro only takes the
    // key and checks its type.
    #[allow(dead_code)]
    #[serde(default)]
    pub app_audio_output: Option<bool>,
    /// Whether the screen stays on while the plugin's own app shows
    /// (default: false).
    // Read by the bundler, as above.
    #[allow(dead_code)]
    #[serde(default)]
    pub app_keeps_screen_on: Option<bool>,
}

/// The `LogLevel` variant for a `log_level` value.
pub fn log_level_variant(level: &str) -> Result<&'static str, String> {
    match level {
        "error" => Ok("Error"),
        "warn" => Ok("Warn"),
        "info" => Ok("Info"),
        "debug" => Ok("Debug"),
        "trace" => Ok("Trace"),
        _ => Err(format!(
            "log_level must be \"error\", \"warn\", \"info\", \"debug\" or \"trace\", got {level:?}"
        )),
    }
}

/// The `MidiProtocol` variant for a `midi_protocol` value.
pub fn midi_protocol_variant(protocol: &str) -> Result<&'static str, String> {
    match protocol {
        "1.0" => Ok("Midi1"),
        "2.0" => Ok("Midi2"),
        _ => Err(format!("midi_protocol must be \"1.0\" or \"2.0\", got {protocol:?}")),
    }
}

/// The `MiddleC` variant for `middle_c` in Config.toml.
pub fn middle_c_variant(middle_c: &str) -> Result<&'static str, String> {
    match middle_c {
        "C3" => Ok("C3"),
        "C4" => Ok("C4"),
        _ => Err(format!("middle_c must be \"C3\" or \"C4\", got {middle_c:?}")),
    }
}

/// Category names in Config.toml and the `Category` variant each one selects.
pub(crate) const CATEGORIES: &[(&str, &str)] = &[
    ("effect", "Effect"),
    ("instrument", "Instrument"),
    ("midi_effect", "MidiEffect"),
    ("generator", "Generator"),
];

/// Look up the `Category` variant for a category name from Config.toml.
pub(crate) fn category_variant(category: &str) -> Result<&'static str, String> {
    match CATEGORIES.iter().find(|(name, _)| *name == category) {
        Some((_, variant)) => Ok(variant),
        None => {
            let names: Vec<&str> = CATEGORIES.iter().map(|(name, _)| *name).collect();
            Err(format!("category must be one of {:?}, got {:?}", names, category))
        }
    }
}

fn validate_uuid(uuid: &str, field: &str) -> Result<(), String> {
    if uuid.len() != 36 {
        return Err(format!(
            "{field} must be a UUID in format XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX, got {:?}",
            uuid
        ));
    }
    for (i, c) in uuid.chars().enumerate() {
        match i {
            8 | 13 | 18 | 23 => {
                if c != '-' {
                    return Err(format!(
                        "{field} has invalid character at position {i}: expected '-', got '{c}'"
                    ));
                }
            }
            _ => {
                if !c.is_ascii_hexdigit() {
                    return Err(format!(
                        "{field} has invalid character at position {i}: expected hex digit, got '{c}'"
                    ));
                }
            }
        }
    }
    Ok(())
}

impl ConfigFile {
    /// Validate the config file contents.
    pub fn validate(&self) -> Result<(), String> {
        if self.manufacturer_code.len() != 4 || !self.manufacturer_code.is_ascii() {
            return Err(format!(
                "manufacturer_code must be exactly 4 ASCII characters, got {:?}",
                self.manufacturer_code
            ));
        }
        if self.plugin_code.len() != 4 || !self.plugin_code.is_ascii() {
            return Err(format!(
                "plugin_code must be exactly 4 ASCII characters, got {:?}",
                self.plugin_code
            ));
        }
        // The bundler writes these into property lists and generated
        // sources, where a line break or another control character breaks
        // the file.
        let texts = [
            ("name", Some(&self.name)),
            ("vendor", self.vendor.as_ref()),
            ("manufacturer_code", Some(&self.manufacturer_code)),
            ("plugin_code", Some(&self.plugin_code)),
            ("app_microphone_usage", self.app_microphone_usage.as_ref()),
        ];
        for (key, text) in texts {
            if text.is_some_and(|text| text.chars().any(char::is_control)) {
                return Err(format!("{key} must not contain control characters such as a line break"));
            }
        }
        category_variant(&self.category)?;
        match (self.category.as_str(), self.midi_input) {
            ("midi_effect", Some(false)) => {
                return Err("a midi_effect needs MIDI input, remove midi_input = false".to_string());
            }
            ("generator", Some(true)) => {
                return Err(
                    "a generator has no MIDI input, use category = \"instrument\" for a plugin that plays MIDI"
                        .to_string(),
                );
            }
            _ => {}
        }
        if let Some(ref level) = self.log_level {
            log_level_variant(level)?;
        }
        if let Some(ref middle_c) = self.middle_c {
            middle_c_variant(middle_c)?;
        }
        if let Some(ref protocol) = self.midi_protocol {
            midi_protocol_variant(protocol)?;
            let midi_input = self
                .midi_input
                .unwrap_or(matches!(self.category.as_str(), "instrument" | "midi_effect"));
            if !midi_input {
                return Err("midi_protocol needs MIDI input (midi_input = true)".to_string());
            }
        }
        if let Some(ref id) = self.vst3_id {
            validate_uuid(id, "vst3_id")?;
        }
        if let Some(ref id) = self.vst3_controller_id {
            validate_uuid(id, "vst3_controller_id")?;
        }
        if let Some(ref usage) = self.app_microphone_usage {
            if self.category != "effect" {
                return Err(format!(
                    "app_microphone_usage needs a plugin with an audio input (category \"effect\"), \
                     got category {:?}",
                    self.category
                ));
            }
            if usage.trim().is_empty() {
                return Err("app_microphone_usage must not be empty".to_string());
            }
        }
        if self.app_audio_output.is_some() && self.category == "midi_effect" {
            return Err("app_audio_output needs a plugin with audio, a midi_effect has none".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unknown_key_is_an_error_that_names_it() {
        let error = toml::from_str::<ConfigFile>(
            "name = \"Test\"\ncategory = \"effect\"\nmanufacturer_code = \"Test\"\n\
             plugin_code = \"test\"\neditor_siz = [400, 300]\n",
        )
        .err()
        .expect("an unknown key is an error")
        .to_string();
        assert!(error.contains("editor_siz"), "{}", error);
    }

    #[test]
    fn test_app_microphone_usage_needs_an_audio_input_and_a_text() {
        let validate = |category: &str, usage: &str| {
            toml::from_str::<ConfigFile>(&format!(
                "name = \"Test\"\ncategory = \"{category}\"\nmanufacturer_code = \"Test\"\n\
                 plugin_code = \"test\"\napp_microphone_usage = \"{usage}\"\n"
            ))
            .expect("a Config.toml with the required fields")
            .validate()
        };
        assert!(validate("effect", "Listens to your instrument.").is_ok());
        assert!(validate("effect", " ").unwrap_err().contains("must not be empty"));
        // No microphone for a plugin that takes no audio in.
        for category in ["instrument", "generator", "midi_effect"] {
            let error = validate(category, "Listens to your instrument.").unwrap_err();
            assert!(error.contains("app_microphone_usage"), "{}", error);
        }
    }

    #[test]
    fn test_control_characters_are_refused() {
        let validate = |extra: &str, name: &str, code: &str| {
            toml::from_str::<ConfigFile>(&format!(
                "name = \"{name}\"\ncategory = \"effect\"\nmanufacturer_code = \"Test\"\n\
                 plugin_code = \"{code}\"\n{extra}"
            ))
            .expect("a Config.toml with the required fields")
            .validate()
        };
        assert!(validate("", "Test", "test").is_ok());
        // TOML escapes put the characters into the values.
        assert!(validate("", "Two\\nLines", "test").unwrap_err().starts_with("name "));
        assert!(validate("", "Test", "ab\\u0001c").unwrap_err().starts_with("plugin_code "));
        assert!(validate("vendor = \"A\\tB\"\n", "Test", "test").unwrap_err().starts_with("vendor "));
        assert!(validate("app_microphone_usage = \"A\\nB\"\n", "Test", "test")
            .unwrap_err()
            .starts_with("app_microphone_usage "));
    }

    #[test]
    fn test_app_audio_output_needs_audio() {
        let validate = |category: &str| {
            toml::from_str::<ConfigFile>(&format!(
                "name = \"Test\"\ncategory = \"{category}\"\nmanufacturer_code = \"Test\"\n\
                 plugin_code = \"test\"\napp_audio_output = true\n"
            ))
            .expect("a Config.toml with the required fields")
            .validate()
        };
        for category in ["effect", "instrument", "generator"] {
            assert!(validate(category).is_ok(), "{category}");
        }
        assert!(validate("midi_effect").unwrap_err().contains("app_audio_output"));
    }

    #[test]
    fn test_app_settings_are_read() {
        let config = toml::from_str::<ConfigFile>(
            "name = \"Test\"\ncategory = \"effect\"\nmanufacturer_code = \"Test\"\n\
             plugin_code = \"test\"\napp_audio_output = false\napp_keeps_screen_on = true\n",
        )
        .expect("a Config.toml with the app's settings");
        assert_eq!(config.app_audio_output, Some(false));
        assert_eq!(config.app_keeps_screen_on, Some(true));
        assert_eq!(config.app_microphone_usage, None);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_midi_input_has_to_fit_the_category() {
        let validate = |category: &str, midi_input: bool| {
            toml::from_str::<ConfigFile>(&format!(
                "name = \"Test\"\ncategory = \"{category}\"\nmanufacturer_code = \"Test\"\n\
                 plugin_code = \"test\"\nmidi_input = {midi_input}\n"
            ))
            .expect("a Config.toml with the required fields")
            .validate()
        };
        assert!(validate("effect", true).is_ok());
        assert!(validate("instrument", false).is_ok());
        assert!(validate("midi_effect", true).is_ok());
        assert!(validate("generator", false).is_ok());

        // A MIDI effect without MIDI input, or a generator with it, is an
        // error that names the way out.
        assert!(validate("midi_effect", false).unwrap_err().contains("midi_input = false"));
        assert!(validate("generator", true).unwrap_err().contains("\"instrument\""));
    }

    #[test]
    fn test_midi_protocol_needs_midi_input() {
        let validate = |category: &str, extra: &str| {
            toml::from_str::<ConfigFile>(&format!(
                "name = \"Test\"\ncategory = \"{category}\"\nmanufacturer_code = \"Test\"\n\
                 plugin_code = \"test\"\n{extra}\n"
            ))
            .expect("a Config.toml with the required fields")
            .validate()
        };
        assert!(validate("instrument", "midi_protocol = \"2.0\"").is_ok());
        assert!(validate("midi_effect", "midi_protocol = \"1.0\"").is_ok());
        assert!(validate("effect", "midi_input = true\nmidi_protocol = \"2.0\"").is_ok());
        assert!(validate("effect", "midi_protocol = \"2.0\"").unwrap_err().contains("midi_input = true"));
        assert!(validate("instrument", "midi_input = false\nmidi_protocol = \"2.0\"").is_err());
        assert!(validate("generator", "midi_protocol = \"1.0\"").is_err());
        assert!(validate("instrument", "midi_protocol = \"2\"").unwrap_err().contains("\"2.0\""));
    }
}
