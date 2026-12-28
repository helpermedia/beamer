//! Serde structs for Config.toml.

use serde::de::{self, DeserializeOwned, Visitor};
use serde::Deserialize;

/// Plugin configuration from Config.toml: the keys at the top level, then
/// a struct for each table.
///
/// A key that is not a field is an error, so that a misspelled key does not
/// leave its setting at the default without a word. Messages name a key in
/// a table by its path (`editor.size`), which TOML reads as the same key.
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
    /// The bundle identifier, the base of those of the plugin's formats
    /// (default: `com.<vendor>.<package>`).
    pub bundle_id: Option<String>,
    /// Plugin URL.
    pub url: Option<String>,
    /// Support email.
    pub email: Option<String>,
    /// Subcategory strings (e.g., ["dynamics", "eq"]).
    pub subcategories: Option<Vec<String>>,
    /// Apply host automation at the sample it is meant for (default: false).
    pub sample_accurate_automation: Option<bool>,
    /// How much the plugin logs to the system log: "error", "warn", "info",
    /// "debug" or "trace". Without it the plugin installs no logger.
    pub log_level: Option<String>,
    /// The `[editor]` table.
    #[serde(default)]
    pub editor: EditorTable,
    /// The `[midi]` table.
    #[serde(default)]
    pub midi: MidiTable,
    /// The `[app]` table.
    #[serde(default)]
    pub app: AppTable,
    /// The `[vst3]` table.
    #[serde(default)]
    pub vst3: Vst3Table,
}

/// The `[editor]` table of Config.toml.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorTable {
    /// Initial editor size as [width, height] in pixels. Required for a
    /// plugin with a web UI.
    pub size: Option<EditorSize>,
    /// Background color shown while web content loads (hex string, e.g. "#1a1a2e").
    pub background_color: Option<String>,
}

/// The editor's size in pixels, read from `[width, height]`.
///
/// Read through a list, so that a list of another length is an error at
/// its place in the file: a pair of numbers would take the first two of a
/// longer list and drop the rest.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(try_from = "Vec<u32>")]
pub struct EditorSize {
    /// Width in pixels, above 0.
    pub width: u32,
    /// Height in pixels, above 0.
    pub height: u32,
}

impl TryFrom<Vec<u32>> for EditorSize {
    type Error = String;

    fn try_from(numbers: Vec<u32>) -> Result<Self, Self::Error> {
        match numbers[..] {
            [width, height] if width > 0 && height > 0 => Ok(Self { width, height }),
            _ => Err(format!(
                "editor.size must be [width, height] in pixels, both above 0, got {numbers:?}"
            )),
        }
    }
}

/// The `[midi]` table of Config.toml.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MidiTable {
    /// Whether the plugin receives MIDI (default: true for instruments and
    /// MIDI effects). An effect with MIDI input is a music effect in AU.
    pub input: Option<bool>,
    /// Whether the plugin sends MIDI (default: true for MIDI effects).
    pub output: Option<bool>,
    /// The MIDI protocol an Audio Unit asks the host for: "1.0" (default)
    /// or "2.0". Needs MIDI input.
    pub protocol: Option<String>,
    /// SysEx bytes one block holds in each direction, counting the F0 and
    /// F7 of each message (default: 16384).
    pub sysex_bytes_per_block: Option<usize>,
    /// The name of MIDI note 60 in note names: "C3" (default) or "C4".
    /// Needs no MIDI input: parameters and the web UI name notes with it.
    pub middle_c: Option<String>,
}

/// The `[app]` table of Config.toml: the plugin's own app.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppTable {
    /// Why the plugin's own app asks for the microphone, as the system
    /// shows it in its question. For a plugin with an audio input.
    pub microphone_usage: Option<String>,
    /// Whether the plugin is heard in its own app (default: true without an
    /// audio input, false with one, where a microphone next to a speaker
    /// feeds back).
    // The bundler builds the app and reads this. The macro only takes the
    // key and checks its type.
    #[allow(dead_code)]
    pub audio_output: Option<bool>,
    /// Whether the screen stays on while the plugin's own app shows
    /// (default: false).
    // Read by the bundler, as above.
    #[allow(dead_code)]
    pub keeps_screen_on: Option<bool>,
}

/// The `[vst3]` table of Config.toml.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vst3Table {
    /// Explicit VST3 UUID override (format: "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX").
    pub id: Option<String>,
    /// Explicit VST3 controller UUID for split component/controller architecture (format: "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX").
    pub controller_id: Option<String>,
}

/// The tables of Config.toml with the keys each takes.
fn tables() -> [(&'static str, &'static [&'static str]); 4] {
    [
        ("editor", keys::<EditorTable>()),
        ("midi", keys::<MidiTable>()),
        ("app", keys::<AppTable>()),
        ("vst3", keys::<Vst3Table>()),
    ]
}

/// Read the text of a Config.toml.
///
/// When serde refuses a key that another part of the file takes, the error
/// says where the key belongs, above serde's message with its line. TOML
/// reads every key after a table's header as part of that table, so a
/// top-level key added at the end of the file lands in the last table.
pub fn parse(text: &str) -> Result<ConfigFile, String> {
    toml::from_str(text).map_err(|error: toml::de::Error| {
        // Serde names the key it refuses: "unknown field `log_level`, ...".
        let refused = error
            .message()
            .strip_prefix("unknown field `")
            .and_then(|rest| rest.split('`').next());
        match refused.and_then(|key| misplaced_key(text, key)) {
            Some(place) => format!("invalid Config.toml: {place}\n\n{error}"),
            None => format!("invalid Config.toml: {error}"),
        }
    })
}

/// Where `key`, which serde refused, belongs, if another part of the file
/// takes it.
fn misplaced_key(text: &str, key: &str) -> Option<String> {
    let file: toml::Table = text.parse().ok()?;
    let tables = tables();
    // A table inside another one gets serde's message, which lists the keys
    // there.
    if tables.iter().any(|(table, _)| *table == key) {
        return None;
    }
    // The table the key belongs in, `None` for the top level.
    let home = if keys::<ConfigFile>().contains(&key) {
        None
    } else {
        Some(tables.iter().find(|(_, keys)| keys.contains(&key))?.0)
    };

    // One pass in the order serde reads the file, so that the first place
    // found is the one serde refused when the key stands in two.
    for (name, value) in &file {
        if name == key {
            if let Some(home) = home {
                return Some(format!("`{key}` is at the top level, but it belongs in the [{home}] table"));
            }
            continue;
        }
        let Some((table, keys)) = tables.iter().find(|(table, _)| *table == name) else {
            continue;
        };
        let toml::Value::Table(entries) = value else {
            continue;
        };
        if !keys.contains(&key) && entries.contains_key(key) {
            return Some(match home {
                None => format!(
                    "`{key}` is in the [{table}] table, but it belongs at the top level, above the first table"
                ),
                Some(home) => format!("`{key}` is in the [{table}] table, but it belongs in the [{home}] table"),
            });
        }
    }
    None
}

/// The keys a struct of Config.toml takes: the names serde gives its fields.
fn keys<T: DeserializeOwned>() -> &'static [&'static str] {
    let mut keys: &'static [&'static str] = &[];
    // The derived `Deserialize` hands its field names to
    // `deserialize_struct`, where `FieldNames` keeps them and stops.
    let _ = T::deserialize(FieldNames(&mut keys));
    keys
}

/// A deserializer that reads nothing but the field names of a struct.
struct FieldNames<'a>(&'a mut &'static [&'static str]);

impl<'de> de::Deserializer<'de> for FieldNames<'_> {
    type Error = de::value::Error;

    fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
        Err(de::Error::custom("only the field names of a struct are read"))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        _visitor: V,
    ) -> Result<V::Value, Self::Error> {
        *self.0 = fields;
        Err(de::Error::custom("only the field names of a struct are read"))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map enum identifier ignored_any
    }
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

/// The `MidiProtocol` variant for a `midi.protocol` value.
pub fn midi_protocol_variant(protocol: &str) -> Result<&'static str, String> {
    match protocol {
        "1.0" => Ok("Midi1"),
        "2.0" => Ok("Midi2"),
        _ => Err(format!("midi.protocol must be \"1.0\" or \"2.0\", got {protocol:?}")),
    }
}

/// The `MiddleC` variant for `midi.middle_c` in Config.toml.
pub fn middle_c_variant(middle_c: &str) -> Result<&'static str, String> {
    match middle_c {
        "C3" => Ok("C3"),
        "C4" => Ok("C4"),
        _ => Err(format!("midi.middle_c must be \"C3\" or \"C4\", got {middle_c:?}")),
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
            ("app.microphone_usage", self.app.microphone_usage.as_ref()),
        ];
        for (key, text) in texts {
            if text.is_some_and(|text| text.chars().any(char::is_control)) {
                return Err(format!("{key} must not contain control characters such as a line break"));
            }
        }
        category_variant(&self.category)?;
        match (self.category.as_str(), self.midi.input) {
            ("midi_effect", Some(false)) => {
                return Err("a midi_effect needs MIDI input, remove midi.input = false".to_string());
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
        if let Some(ref middle_c) = self.midi.middle_c {
            middle_c_variant(middle_c)?;
        }
        if let Some(ref protocol) = self.midi.protocol {
            midi_protocol_variant(protocol)?;
            let midi_input = self
                .midi
                .input
                .unwrap_or(matches!(self.category.as_str(), "instrument" | "midi_effect"));
            if !midi_input {
                return Err("midi.protocol needs MIDI input (midi.input = true)".to_string());
            }
        }
        if let Some(ref id) = self.vst3.id {
            validate_uuid(id, "vst3.id")?;
        }
        if let Some(ref id) = self.vst3.controller_id {
            validate_uuid(id, "vst3.controller_id")?;
        }
        if let Some(ref usage) = self.app.microphone_usage {
            if self.category != "effect" {
                return Err(format!(
                    "app.microphone_usage needs a plugin with an audio input (category \"effect\"), \
                     got category {:?}",
                    self.category
                ));
            }
            if usage.trim().is_empty() {
                return Err("app.microphone_usage must not be empty".to_string());
            }
        }
        if self.app.audio_output.is_some() && self.category == "midi_effect" {
            return Err("app.audio_output needs a plugin with audio, a midi_effect has none".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Config.toml with the required keys for `category`, then `rest`.
    fn config(category: &str, rest: &str) -> Result<ConfigFile, String> {
        parse(&format!(
            "name = \"Test\"\ncategory = \"{category}\"\nmanufacturer_code = \"Test\"\n\
             plugin_code = \"test\"\n{rest}"
        ))
    }

    /// The same Config.toml, validated.
    fn validate(category: &str, rest: &str) -> Result<(), String> {
        config(category, rest).expect("a Config.toml with the required keys").validate()
    }

    #[test]
    fn test_unknown_key_is_an_error_that_names_it() {
        let error = config("effect", "[editor]\nsiz = [400, 300]\n").err().expect("an unknown key is an error");
        assert!(error.contains("unknown field `siz`"), "{}", error);
        let error = config("effect", "editor_size = [400, 300]\n").err().expect("an unknown key is an error");
        assert!(error.contains("editor_size"), "{}", error);
    }

    #[test]
    fn test_tables_and_dotted_keys_are_read_alike() {
        let headers = config(
            "effect",
            "[editor]\nsize = [400, 300]\n\n[midi]\ninput = true\nmiddle_c = \"C4\"\n\n\
             [vst3]\nid = \"12345678-9ABC-DEF0-1234-567890ABCDEF\"\n",
        )
        .expect("a Config.toml with tables");
        let dotted = config(
            "effect",
            "editor.size = [400, 300]\nmidi.input = true\nmidi.middle_c = \"C4\"\n\
             vst3.id = \"12345678-9ABC-DEF0-1234-567890ABCDEF\"\n",
        )
        .expect("a Config.toml with dotted keys");
        for config in [headers, dotted] {
            assert_eq!(config.editor.size, Some(EditorSize { width: 400, height: 300 }));
            assert_eq!(config.midi.input, Some(true));
            assert_eq!(config.midi.middle_c.as_deref(), Some("C4"));
            assert_eq!(config.vst3.id.as_deref(), Some("12345678-9ABC-DEF0-1234-567890ABCDEF"));
            assert!(config.validate().is_ok());
        }
    }

    #[test]
    fn test_misplaced_key_says_where_it_belongs() {
        // A top-level key after a table is read as part of that table.
        let error = config("effect", "[app]\naudio_output = false\nlog_level = \"warn\"\n").err().unwrap();
        assert!(error.contains("`log_level` is in the [app] table, but it belongs at the top level"), "{}", error);

        // A key of a table at the top level, or in another table.
        let error = config("effect", "middle_c = \"C4\"\n").err().unwrap();
        assert!(error.contains("`middle_c` is at the top level, but it belongs in the [midi] table"), "{}", error);
        let error = config("effect", "[app]\nsize = [400, 300]\n").err().unwrap();
        assert!(error.contains("`size` is in the [app] table, but it belongs in the [editor] table"), "{}", error);

        // A dotted key is the same key.
        let error = config("effect", "app.log_level = \"warn\"\n").err().unwrap();
        assert!(error.contains("`log_level` is in the [app] table"), "{}", error);

        // Serde's message follows, with the line of the key.
        let error = config("effect", "[app]\naudio_output = false\nlog_level = \"warn\"\n").err().unwrap();
        assert!(error.contains("line 7"), "{}", error);
        assert!(error.contains("unknown field `log_level`"), "{}", error);

        // With two misplaced keys the hint names the one serde refuses.
        let error = config("effect", "[editor]\nvendor = \"v\"\n\n[app]\nemail = \"e\"\n").err().unwrap();
        let refused = error.split("unknown field `").nth(1).and_then(|rest| rest.split('`').next()).unwrap();
        assert!(error.contains(&format!("invalid Config.toml: `{refused}` is in the")), "{}", error);

        // With one key in two wrong places the hint names the place serde
        // refuses, whose line follows (serde reads [app] before [editor]).
        let error = config("effect", "[editor]\nvendor = \"v\"\n\n[app]\nvendor = \"w\"\n").err().unwrap();
        assert!(error.contains("`vendor` is in the [app] table"), "{}", error);
        assert!(error.contains("line 9"), "{}", error);
        let error = config("effect", "input = true\n\n[app]\ninput = true\n").err().unwrap();
        assert!(error.contains("`input` is in the [app] table, but it belongs in the [midi] table"), "{}", error);
        assert!(error.contains("line 8"), "{}", error);

        // A quoted key is the same key.
        let error = config("effect", "[app]\n\"log_level\" = \"warn\"\n").err().unwrap();
        assert!(error.contains("`log_level` is in the [app] table"), "{}", error);

        // A type error gets no hint, though a key stands in the wrong place
        // (serde reads [app] before [midi]).
        let error = config("effect", "[app]\naudio_output = \"yes\"\n\n[midi]\nlog_level = \"warn\"\n").err().unwrap();
        assert!(error.contains("invalid type"), "{}", error);
        assert!(!error.contains("belongs"), "{}", error);

        // A key that belongs nowhere keeps serde's message alone, as does a
        // table inside another.
        let error = config("effect", "[app]\nsizes = [400, 300]\n").err().unwrap();
        assert!(error.contains("unknown field `sizes`"), "{}", error);
        assert!(!error.contains("belongs"), "{}", error);
        let error = config("effect", "[app.midi]\ninput = true\n").err().unwrap();
        assert!(error.contains("unknown field `midi`"), "{}", error);
        assert!(!error.contains("belongs"), "{}", error);
    }

    #[test]
    fn test_each_key_has_one_place() {
        // The hints name one place for a key, so no key name may be taken
        // by two parts of the file.
        let mut places: Vec<&str> = keys::<ConfigFile>().to_vec();
        for (_, keys) in tables() {
            places.extend_from_slice(keys);
        }
        let count = places.len();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), count, "a key name in two places");
    }

    #[test]
    fn test_keys_are_the_names_of_the_fields() {
        assert_eq!(keys::<EditorTable>(), ["size", "background_color"]);
        assert_eq!(keys::<Vst3Table>(), ["id", "controller_id"]);
        // Each table is a field of the file.
        let top_level = keys::<ConfigFile>();
        for (table, keys) in tables() {
            assert!(top_level.contains(&table), "{table}");
            assert!(!keys.is_empty(), "{table}");
        }
    }

    #[test]
    fn test_app_microphone_usage_needs_an_audio_input_and_a_text() {
        let validate = |category: &str, usage: &str| validate(category, &format!("[app]\nmicrophone_usage = \"{usage}\"\n"));
        assert!(validate("effect", "Listens to your instrument.").is_ok());
        assert!(validate("effect", " ").unwrap_err().contains("must not be empty"));
        // No microphone for a plugin that takes no audio in.
        for category in ["instrument", "generator", "midi_effect"] {
            let error = validate(category, "Listens to your instrument.").unwrap_err();
            assert!(error.contains("app.microphone_usage"), "{}", error);
        }
    }

    #[test]
    fn test_control_characters_are_refused() {
        let validate = |extra: &str, name: &str, code: &str| {
            parse(&format!(
                "name = \"{name}\"\ncategory = \"effect\"\nmanufacturer_code = \"Test\"\n\
                 plugin_code = \"{code}\"\n{extra}"
            ))
            .expect("a Config.toml with the required keys")
            .validate()
        };
        assert!(validate("", "Test", "test").is_ok());
        // TOML escapes put the characters into the values.
        assert!(validate("", "Two\\nLines", "test").unwrap_err().starts_with("name "));
        assert!(validate("", "Test", "ab\\u0001c").unwrap_err().starts_with("plugin_code "));
        assert!(validate("vendor = \"A\\tB\"\n", "Test", "test").unwrap_err().starts_with("vendor "));
        assert!(validate("[app]\nmicrophone_usage = \"A\\nB\"\n", "Test", "test")
            .unwrap_err()
            .starts_with("app.microphone_usage "));
    }

    #[test]
    fn test_app_audio_output_needs_audio() {
        for category in ["effect", "instrument", "generator"] {
            assert!(validate(category, "[app]\naudio_output = true\n").is_ok(), "{category}");
        }
        assert!(validate("midi_effect", "[app]\naudio_output = true\n").unwrap_err().contains("app.audio_output"));
    }

    #[test]
    fn test_app_settings_are_read() {
        let config = config("effect", "[app]\naudio_output = false\nkeeps_screen_on = true\n")
            .expect("a Config.toml with the app's settings");
        assert_eq!(config.app.audio_output, Some(false));
        assert_eq!(config.app.keeps_screen_on, Some(true));
        assert_eq!(config.app.microphone_usage, None);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_midi_input_has_to_fit_the_category() {
        let validate = |category: &str, input: bool| validate(category, &format!("[midi]\ninput = {input}\n"));
        assert!(validate("effect", true).is_ok());
        assert!(validate("instrument", false).is_ok());
        assert!(validate("midi_effect", true).is_ok());
        assert!(validate("generator", false).is_ok());

        // A MIDI effect without MIDI input, or a generator with it, is an
        // error that names the way out.
        assert!(validate("midi_effect", false).unwrap_err().contains("midi.input = false"));
        assert!(validate("generator", true).unwrap_err().contains("\"instrument\""));
    }

    #[test]
    fn test_midi_protocol_needs_midi_input() {
        let validate = |category: &str, midi: &str| validate(category, &format!("[midi]\n{midi}\n"));
        assert!(validate("instrument", "protocol = \"2.0\"").is_ok());
        assert!(validate("midi_effect", "protocol = \"1.0\"").is_ok());
        assert!(validate("effect", "input = true\nprotocol = \"2.0\"").is_ok());
        assert!(validate("effect", "protocol = \"2.0\"").unwrap_err().contains("midi.input = true"));
        assert!(validate("instrument", "input = false\nprotocol = \"2.0\"").is_err());
        assert!(validate("generator", "protocol = \"1.0\"").is_err());
        assert!(validate("instrument", "protocol = \"2\"").unwrap_err().contains("\"2.0\""));
    }

    #[test]
    fn test_editor_size_is_two_numbers_above_0() {
        let size = |size: &str| config("effect", &format!("[editor]\nsize = {size}\n")).map(|config| config.editor.size);
        assert_eq!(size("[400, 300]"), Ok(Some(EditorSize { width: 400, height: 300 })));
        for wrong in ["[400, 300, 200]", "[400]", "[]", "[0, 300]", "[400, 0]"] {
            let error = size(wrong).expect_err(wrong);
            assert!(error.contains("editor.size must be [width, height] in pixels"), "{wrong}: {error}");
            // The error points at the value.
            assert!(error.contains("line 6"), "{wrong}: {error}");
        }
        assert!(size("[-400, 300]").is_err());
    }

    #[test]
    fn test_middle_c_needs_no_midi_input() {
        assert!(validate("effect", "[midi]\nmiddle_c = \"C4\"\n").is_ok());
        assert!(validate("effect", "[midi]\nmiddle_c = \"C5\"\n").unwrap_err().contains("midi.middle_c"));
    }
}
