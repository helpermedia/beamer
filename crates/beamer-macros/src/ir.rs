//! Intermediate representation for the model and group attributes.
//!
//! This module defines the data structures that represent a parsed model
//! or nested group, after AST parsing but before code generation.

use proc_macro2::Span;

// =============================================================================
// Declarative Attribute Types
// =============================================================================

/// Parsed declarative attributes from `#[parameter(...)]`.
#[derive(Debug, Clone, Default)]
pub struct ParameterAttributes {
    /// Display name (e.g., "Gain")
    pub name: Option<String>,
    /// Default value
    pub default: Option<ParameterDefault>,
    /// Value range
    pub range: Option<RangeSpec>,
    /// Parameter kind (db, hz, percent, etc.)
    pub kind: Option<ParameterKind>,
    /// Short name for constrained UIs
    pub short_name: Option<String>,
    /// Smoothing configuration
    pub smoothing: Option<SmoothingSpec>,
    /// Whether this is a bypass parameter
    pub bypass: bool,
    /// Visual grouping for DAW display (without a nested group).
    /// Parameters with the same group name will appear together in the DAW.
    pub group: Option<String>,
    /// Step size for discrete float parameters.
    pub step: Option<f64>,
}

impl ParameterAttributes {
    /// Check if all required attributes are present for a given parameter type.
    pub fn has_required_for(&self, parameter_type: ParameterType) -> bool {
        match parameter_type {
            ParameterType::Float => {
                self.name.is_some()
                    && self.default.is_some()
                    && (self.range.is_some() || self.kind.as_ref().is_some_and(|k| k.has_default_range()))
            }
            ParameterType::Int => {
                self.name.is_some() && self.default.is_some() && self.range.is_some()
            }
            ParameterType::Bool => {
                self.bypass || (self.name.is_some() && self.default.is_some())
            }
            ParameterType::Enum => self.name.is_some(),
        }
    }
}

/// Default value for a parameter.
#[derive(Debug, Clone)]
pub enum ParameterDefault {
    Float(f64),
    Int(i64),
    Bool(bool),
}

/// Range specification parsed from `range = start..=end`.
#[derive(Debug, Clone)]
pub struct RangeSpec {
    /// Start bound expression (stored for codegen)
    pub start: f64,
    /// End bound expression (stored for codegen)
    pub end: f64,
    /// Span for error reporting
    pub span: Span,
}

/// Parameter kind that determines the constructor and formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind {
    // Float kinds
    Db,
    DbLog,
    DbLogOffset,
    Hz,
    Ms,
    Seconds,
    Percent,
    Pan,
    Ratio,
    Linear,

    // Int kinds
    Semitones,
    NoteNumber,
}

impl ParameterKind {
    /// Parse a kind from a string.
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "db" => Some(ParameterKind::Db),
            "db_log" => Some(ParameterKind::DbLog),
            "db_log_offset" => Some(ParameterKind::DbLogOffset),
            "hz" => Some(ParameterKind::Hz),
            "ms" => Some(ParameterKind::Ms),
            "seconds" => Some(ParameterKind::Seconds),
            "percent" => Some(ParameterKind::Percent),
            "pan" => Some(ParameterKind::Pan),
            "ratio" => Some(ParameterKind::Ratio),
            "linear" => Some(ParameterKind::Linear),
            "semitones" => Some(ParameterKind::Semitones),
            "note_number" => Some(ParameterKind::NoteNumber),
            _ => None,
        }
    }

    /// Check if this kind has a default range (a `range` attribute is
    /// optional and replaces it).
    pub fn has_default_range(&self) -> bool {
        matches!(self, ParameterKind::Percent | ParameterKind::Pan)
    }

    /// Get the range used when a kind that has one is given no `range`.
    pub fn default_range(&self) -> Option<(f64, f64)> {
        match self {
            ParameterKind::Percent => Some((0.0, 1.0)),
            ParameterKind::Pan => Some((-1.0, 1.0)),
            _ => None,
        }
    }
}

/// Smoothing specification parsed from `smoothing = "exp:5.0"`.
#[derive(Debug, Clone)]
pub struct SmoothingSpec {
    /// Smoothing style
    pub style: SmoothingStyle,
    /// Time in milliseconds
    pub time_ms: f64,
    /// Span for error reporting
    pub span: Span,
}

/// Smoothing style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmoothingStyle {
    Exponential,
    Linear,
}

impl SmoothingStyle {
    /// Parse from string prefix (e.g., "exp" or "linear").
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "exp" => Some(SmoothingStyle::Exponential),
            "linear" => Some(SmoothingStyle::Linear),
            _ => None,
        }
    }
}

// =============================================================================
// Core IR Types
// =============================================================================

/// Intermediate representation of a model struct or of a nested group in
/// one: its parameters, `State` fields, event queue and other fields.
///
/// This captures all the information needed to generate the trait implementations.
#[allow(dead_code)]
pub struct ModelIR {
    /// The struct name (e.g., `GainModel`)
    pub struct_name: syn::Ident,
    /// Generic parameters, if any
    pub generics: syn::Generics,
    /// All fields in the struct
    pub fields: Vec<FieldIR>,
    /// Span for error reporting
    pub span: Span,
    /// Whether to generate `Default` when the attributes allow it. False
    /// with `no_default`, for a struct that writes its own.
    pub generate_default: bool,
    /// Whether to generate `WebViewDispatch`: for the model of a plugin,
    /// not for a nested group.
    pub generate_dispatch: bool,
    /// Whether to generate the constants of the group ids
    /// (`PARAMETER_GROUP_*`, `GROUP_*`): for a model, which can be the
    /// root of a plugin, not for a nested group, whose ids depend on the
    /// field it sits in.
    pub generate_group_consts: bool,
}

/// A single field of a model or of a nested group.
pub enum FieldIR {
    /// A direct parameter field (boxed to reduce enum size)
    Parameter(Box<ParameterFieldIR>),
    /// A nested group (boxed to reduce enum size)
    Nested(Box<NestedFieldIR>),
    /// A `State` field that is saved with the plugin state.
    State(Box<StateFieldIR>),
    /// A sender or an event the struct declares for the web UI.
    WebView(Box<WebViewFieldIR>),
    /// A field without an attribute. It is not part of the parameters or
    /// the saved state. The generated `Default` initializes it with its
    /// own default.
    Other(syn::Ident),
    /// A `WebViewEventQueue` field: the plugin's queue of events for the
    /// web UI, which the format wrappers find through
    /// `WebViewFields::webview_queue`. Initialized like `Other`.
    EventQueue(syn::Ident),
}

/// A field with `#[state(id = "...")]`.
pub struct StateFieldIR {
    /// Field name (e.g., `sample_path`).
    pub field_name: syn::Ident,
    /// Field type (e.g., `State<PathBuf>`), for the page's model types.
    pub field_type: syn::Type,
    /// The id the value is saved under.
    pub string_id: String,
    /// Span for error reporting.
    pub span: Span,
}

/// What a field declares for the web UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebViewFieldKind {
    /// `#[value(id = "...")]` on a `WebViewValue<T>`.
    Value,
    /// `#[stream(id = "...")]` on a `WebViewStream<T>`.
    Stream,
    /// `#[event(id = "...")]` on a `WebViewEvent<T>`.
    Event,
}

impl WebViewFieldKind {
    /// Every kind, in the order of the attributes.
    pub const ALL: [WebViewFieldKind; 3] = [Self::Value, Self::Stream, Self::Event];

    /// The name of the field attribute.
    pub fn attribute(self) -> &'static str {
        match self {
            Self::Value => "value",
            Self::Stream => "stream",
            Self::Event => "event",
        }
    }

    /// The name of the field type.
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Value => "WebViewValue",
            Self::Stream => "WebViewStream",
            Self::Event => "WebViewEvent",
        }
    }

    /// The method of `beamer::webview::ModelTypes` that lists it.
    pub fn model_types_method(self) -> &'static str {
        match self {
            Self::Value => "value",
            Self::Stream => "stream",
            Self::Event => "event",
        }
    }
}

/// A field with `#[value]`, `#[stream]` or `#[event]`: a sender or an
/// event for the web UI.
pub struct WebViewFieldIR {
    /// Field name (e.g., `meters`).
    pub field_name: syn::Ident,
    /// Field type (e.g., `WebViewValue<Meters>`).
    pub field_type: syn::Type,
    /// What the field declares.
    pub kind: WebViewFieldKind,
    /// The name the page knows it by, before the names of nested groups.
    pub id: String,
    /// Span for error reporting.
    pub span: Span,
}

/// A direct parameter field.
#[allow(dead_code)]
pub struct ParameterFieldIR {
    /// Field name (e.g., `gain`)
    pub field_name: syn::Ident,
    /// Parameter type (Float, Int, Bool)
    pub parameter_type: ParameterType,
    /// String ID from `#[parameter(id = "...")]`
    pub string_id: String,
    /// FNV-1a hash of the string ID: the id that hosts see when the
    /// struct is the root. Only used to find collisions within the struct.
    pub hash_id: u32,
    /// Span for error reporting
    pub span: Span,
    /// Declarative attributes (name, default, range, etc.)
    pub attributes: ParameterAttributes,
}

impl ParameterFieldIR {
    /// Check if this parameter has all required declarative attributes.
    pub fn has_declarative_attributes(&self) -> bool {
        self.attributes.has_required_for(self.parameter_type)
    }
}

/// A field that holds a nested group.
#[allow(dead_code)]
pub struct NestedFieldIR {
    /// Field name (e.g., `output`)
    pub field_name: syn::Ident,
    /// Field type (e.g., `OutputGroup`)
    pub field_type: syn::Type,
    /// Group name from `#[nested(group = "...")]`
    pub group_name: String,
    /// Span for error reporting
    pub span: Span,
}

/// The type of a parameter field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterType {
    Float,
    Int,
    Bool,
    Enum,
}

impl ModelIR {
    /// Iterate over all parameter fields (excluding nested).
    pub fn parameter_fields(&self) -> impl Iterator<Item = &ParameterFieldIR> {
        self.fields.iter().filter_map(|f| match f {
            FieldIR::Parameter(p) => Some(p.as_ref()),
            _ => None,
        })
    }

    /// Iterate over all nested fields.
    pub fn nested_fields(&self) -> impl Iterator<Item = &NestedFieldIR> {
        self.fields.iter().filter_map(|f| match f {
            FieldIR::Nested(n) => Some(n.as_ref()),
            _ => None,
        })
    }

    /// Iterate over the `WebViewEventQueue` fields.
    pub fn event_queue_fields(&self) -> impl Iterator<Item = &syn::Ident> {
        self.fields.iter().filter_map(|f| match f {
            FieldIR::EventQueue(field) => Some(field),
            _ => None,
        })
    }

    /// Iterate over the senders and events for the web UI.
    pub fn webview_fields(&self) -> impl Iterator<Item = &WebViewFieldIR> {
        self.fields.iter().filter_map(|f| match f {
            FieldIR::WebView(w) => Some(w.as_ref()),
            _ => None,
        })
    }

    /// Iterate over all `State` fields.
    pub fn state_fields(&self) -> impl Iterator<Item = &StateFieldIR> {
        self.fields.iter().filter_map(|f| match f {
            FieldIR::State(s) => Some(s.as_ref()),
            _ => None,
        })
    }

    /// Count of direct parameter fields.
    pub fn parameter_count(&self) -> usize {
        self.parameter_fields().count()
    }

    /// Check if there are any nested fields.
    pub fn has_nested(&self) -> bool {
        self.nested_fields().next().is_some()
    }

    /// Check if all parameter fields have complete declarative attributes.
    ///
    /// When true the macro generates a `Default` implementation, unless the
    /// struct asked for no `Default`.
    pub fn can_generate_default(&self) -> bool {
        self.generate_default && self.parameter_fields().all(|p| p.has_declarative_attributes())
    }

    /// Check if any parameters have flat group attributes.
    pub fn has_flat_groups(&self) -> bool {
        self.parameter_fields().any(|p| p.attributes.group.is_some())
    }

    /// Get unique flat group names in order of first occurrence.
    pub fn flat_group_names(&self) -> Vec<&str> {
        let mut seen = std::collections::HashSet::new();
        let mut groups = Vec::new();
        for parameter in self.parameter_fields() {
            if let Some(ref group) = parameter.attributes.group {
                if seen.insert(group.as_str()) {
                    groups.push(group.as_str());
                }
            }
        }
        groups
    }
}

/// The name of the constant that holds the id of a flat group:
/// `PARAMETER_GROUP_` and the group's name in capitals. Letters and digits
/// a Rust identifier may hold are kept. Every run of other characters
/// becomes one underscore, none at the start or the end. "Amp & Filter"
/// gives `PARAMETER_GROUP_AMP_FILTER`, "Égaliseur"
/// `PARAMETER_GROUP_ÉGALISEUR`. `None` when the name has no letter or
/// digit.
pub fn flat_group_const_name(group_name: &str) -> Option<String> {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for c in group_name.chars().flat_map(char::to_uppercase) {
        if c.is_alphanumeric() && unicode_ident::is_xid_continue(c) {
            word.push(c);
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    if words.is_empty() {
        None
    } else {
        Some(format!("PARAMETER_GROUP_{}", words.join("_")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flat_group_const_name() {
        assert_eq!(flat_group_const_name("Filter").as_deref(), Some("PARAMETER_GROUP_FILTER"));
        assert_eq!(flat_group_const_name("Amp Envelope").as_deref(), Some("PARAMETER_GROUP_AMP_ENVELOPE"));
        assert_eq!(flat_group_const_name("Amp & Filter").as_deref(), Some("PARAMETER_GROUP_AMP_FILTER"));
        assert_eq!(flat_group_const_name(" (Osc 2) ").as_deref(), Some("PARAMETER_GROUP_OSC_2"));
        assert_eq!(flat_group_const_name("my_group").as_deref(), Some("PARAMETER_GROUP_MY_GROUP"));
        assert_eq!(flat_group_const_name("2nd").as_deref(), Some("PARAMETER_GROUP_2ND"));
        assert_eq!(flat_group_const_name("Égaliseur").as_deref(), Some("PARAMETER_GROUP_ÉGALISEUR"));
        assert_eq!(flat_group_const_name("Größe").as_deref(), Some("PARAMETER_GROUP_GRÖSSE"));
        assert_eq!(flat_group_const_name("Фильтр").as_deref(), Some("PARAMETER_GROUP_ФИЛЬТР"));
        assert_eq!(flat_group_const_name("音量").as_deref(), Some("PARAMETER_GROUP_音量"));
        // "²" is a digit to Unicode but cannot stand in an identifier.
        assert_eq!(flat_group_const_name("Mix²").as_deref(), Some("PARAMETER_GROUP_MIX"));
        assert_eq!(flat_group_const_name(""), None);
        assert_eq!(flat_group_const_name(" & "), None);
        assert_eq!(flat_group_const_name("½"), None);
    }
}
