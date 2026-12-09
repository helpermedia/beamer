//! AST parsing for the model and group attributes.
//!
//! This module transforms `syn::DeriveInput` into our intermediate representation.

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Field, Fields, LitStr};

use beamer_utils::fnv1a_32;
use crate::ir::{
    flat_group_const_name, FieldIR, NestedFieldIR, ParameterAttributes, ParameterDefault, ParameterFieldIR, ParameterKind, ParameterType,
    ModelIR, RangeSpec, SmoothingSpec, SmoothingStyle, StateFieldIR, WebViewFieldIR, WebViewFieldKind,
};
use crate::range_eval;

/// The field attributes the macros read: a field is a parameter, a nested
/// group, a `State` field, a sender or an event for the web UI.
pub const FIELD_ATTRIBUTES: [&str; 6] = ["parameter", "nested", "state", "value", "stream", "event"];

/// Parse a `DeriveInput` into our intermediate representation.
///
/// `macro_name` is how the macro is written in its error messages, such as
/// `#[beamer::model]`.
pub fn parse(input: DeriveInput, macro_name: &str) -> syn::Result<ModelIR> {
    // Ensure it's a struct with named fields
    let data_struct = match &input.data {
        Data::Struct(s) => s,
        Data::Enum(_) => {
            return Err(syn::Error::new_spanned(
                &input,
                format!("{macro_name} only supports structs, not enums"),
            ))
        }
        Data::Union(_) => {
            return Err(syn::Error::new_spanned(
                &input,
                format!("{macro_name} only supports structs, not unions"),
            ))
        }
    };

    let fields = match &data_struct.fields {
        Fields::Named(named) => &named.named,
        Fields::Unnamed(_) => {
            return Err(syn::Error::new_spanned(
                &input,
                format!("{macro_name} only supports structs with named fields"),
            ))
        }
        Fields::Unit => {
            return Err(syn::Error::new_spanned(
                &input,
                format!("{macro_name} requires at least one field"),
            ))
        }
    };

    // Parse each field
    let mut parsed_fields = Vec::new();
    for field in fields {
        parsed_fields.push(parse_field(field)?);
    }

    // Fields without an attribute do not make a model or a group.
    if parsed_fields
        .iter()
        .all(|field| matches!(field, FieldIR::Other(_) | FieldIR::EventQueue(_)))
    {
        return Err(syn::Error::new_spanned(
            &input,
            format!(
                "{macro_name} requires at least one #[parameter], #[nested], #[state], #[value], #[stream] or #[event] field"
            ),
        ));
    }

    Ok(ModelIR {
        struct_name: input.ident.clone(),
        generics: input.generics.clone(),
        fields: parsed_fields,
        span: Span::call_site(),
        generate_default: true,
        generate_dispatch: false,
        generate_group_consts: false,
    })
}

/// Parse a single field. A field without one of the attributes is kept as
/// `FieldIR::Other`.
fn parse_field(field: &Field) -> syn::Result<FieldIR> {
    // A field is one thing: a parameter, a nested group or a state.
    let kinds = field
        .attrs
        .iter()
        .filter(|attr| FIELD_ATTRIBUTES.iter().any(|kind| attr.path().is_ident(kind)))
        .count();
    if kinds > 1 {
        return Err(syn::Error::new_spanned(
            field,
            "a field can have only one of #[parameter], #[nested], #[state], #[value], #[stream] and #[event]",
        ));
    }

    for attr in &field.attrs {
        if attr.path().is_ident("parameter") {
            return parse_parameter_field(field, attr).map(|p| FieldIR::Parameter(Box::new(p)));
        }
        if attr.path().is_ident("nested") {
            return parse_nested_field(field, attr).map(|n| FieldIR::Nested(Box::new(n)));
        }
        if attr.path().is_ident("state") {
            return parse_state_field(field, attr).map(|s| FieldIR::State(Box::new(s)));
        }
        for kind in WebViewFieldKind::ALL {
            if attr.path().is_ident(kind.attribute()) {
                return parse_webview_field(field, attr, kind).map(|w| FieldIR::WebView(Box::new(w)));
            }
        }
    }

    // Check if this field LOOKS like a parameter type but lacks the attribute
    if let Some(type_name) = extract_type_name(&field.ty) {
        if matches!(
            type_name.as_str(),
            "FloatParameter" | "IntParameter" | "BoolParameter" | "EnumParameter"
        ) {
            return Err(syn::Error::new_spanned(
                field,
                format!(
                    "{} field is missing #[parameter(id = \"...\")] attribute",
                    type_name
                ),
            ));
        }
        // A `State` without the attribute would never be saved.
        if type_name == "State" {
            return Err(syn::Error::new_spanned(
                field,
                "State field is missing #[state(id = \"...\")] attribute",
            ));
        }
        // A sender or an event without the attribute has no name and no
        // queue.
        if let Some(kind) = WebViewFieldKind::ALL.into_iter().find(|kind| kind.type_name() == type_name) {
            return Err(syn::Error::new_spanned(
                field,
                format!(
                    "{} field is missing #[{}(id = \"...\")] attribute",
                    type_name,
                    kind.attribute()
                ),
            ));
        }
    }

    let field_name = field
        .ident
        .clone()
        .ok_or_else(|| syn::Error::new_spanned(field, "expected named field"))?;
    // The queue of events for the web UI, recognized by the name of its
    // type. A type alias, a renamed import or a wrapper such as `Option`
    // hides it; the queue then reports its first event that nothing
    // delivers.
    if extract_type_name(&field.ty).as_deref() == Some("WebViewEventQueue") {
        return Ok(FieldIR::EventQueue(field_name));
    }
    Ok(FieldIR::Other(field_name))
}

/// Parse a field with `#[state(id = "...")]` attribute.
fn parse_state_field(field: &Field, attr: &syn::Attribute) -> syn::Result<StateFieldIR> {
    let field_name = field
        .ident
        .clone()
        .ok_or_else(|| syn::Error::new_spanned(field, "expected named field"))?;

    if extract_type_name(&field.ty).as_deref() != Some("State") {
        return Err(syn::Error::new_spanned(
            &field.ty,
            "#[state] can only be used on State<T> fields",
        ));
    }

    let mut string_id: Option<String> = None;

    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("id") {
            let value: LitStr = meta.value()?.parse()?;
            string_id = Some(value.value());
            Ok(())
        } else {
            Err(meta.error("unknown attribute. Expected: id"))
        }
    })?;

    let string_id = string_id.ok_or_else(|| {
        syn::Error::new_spanned(
            attr,
            format!(
                "#[state] on field `{}` requires an id: #[state(id = \"...\")]",
                field_name
            ),
        )
    })?;

    // The id is one segment of the path the value is saved under.
    if string_id.is_empty() || string_id.contains('/') {
        return Err(syn::Error::new_spanned(
            attr,
            format!(
                "state id '{}' must not be empty and cannot contain '/' (it separates path segments in the saved state)",
                string_id
            ),
        ));
    }

    Ok(StateFieldIR {
        field_name,
        field_type: field.ty.clone(),
        string_id,
        span: attr.span(),
    })
}

/// Parse a field with `#[value(id = "...")]`, `#[stream(id = "...")]` or
/// `#[event(id = "...")]`.
fn parse_webview_field(field: &Field, attr: &syn::Attribute, kind: WebViewFieldKind) -> syn::Result<WebViewFieldIR> {
    let field_name = field
        .ident
        .clone()
        .ok_or_else(|| syn::Error::new_spanned(field, "expected named field"))?;
    let attribute = kind.attribute();

    if extract_type_name(&field.ty).as_deref() != Some(kind.type_name()) {
        return Err(syn::Error::new_spanned(
            &field.ty,
            format!("#[{attribute}] can only be used on {}<T> fields", kind.type_name()),
        ));
    }

    let mut id: Option<String> = None;
    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("id") {
            let value: LitStr = meta.value()?.parse()?;
            id = Some(value.value());
            Ok(())
        } else {
            Err(meta.error("unknown attribute. Expected: id"))
        }
    })?;

    let id = id.ok_or_else(|| {
        syn::Error::new_spanned(
            attr,
            format!("#[{attribute}] on field `{field_name}` requires an id: #[{attribute}(id = \"...\")]"),
        )
    })?;

    // In a nested group the name gets the group's field name in front, so
    // the id is one segment of the path.
    if id.is_empty() || id.contains('/') {
        return Err(syn::Error::new_spanned(
            attr,
            format!("{attribute} id '{id}' must not be empty and cannot contain '/' (it separates the names of nested groups)"),
        ));
    }

    Ok(WebViewFieldIR {
        field_name,
        field_type: field.ty.clone(),
        kind,
        id,
        span: attr.span(),
    })
}

/// Parse a field with `#[parameter(...)]` attribute.
///
/// Supports both minimal and declarative styles:
/// - Minimal: `#[parameter(id = "gain")]` (requires manual Default)
/// - Declarative: `#[parameter(id = "gain", name = "Gain", default = 0.0, range = -60.0..=12.0, kind = "db")]`
fn parse_parameter_field(field: &Field, attr: &syn::Attribute) -> syn::Result<ParameterFieldIR> {
    let field_name = field
        .ident
        .clone()
        .ok_or_else(|| syn::Error::new_spanned(field, "Field must have a name"))?;

    // Parse the attribute using syn 2.x API
    let mut string_id: Option<String> = None;
    let mut attributes = ParameterAttributes::default();

    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("id") {
            let value: syn::LitStr = meta.value()?.parse()?;
            string_id = Some(value.value());
            Ok(())
        } else if meta.path.is_ident("name") {
            let value: syn::LitStr = meta.value()?.parse()?;
            attributes.name = Some(value.value());
            Ok(())
        } else if meta.path.is_ident("default") {
            attributes.default = Some(parse_default_value(&meta)?);
            Ok(())
        } else if meta.path.is_ident("range") {
            attributes.range = Some(parse_range_spec(&meta)?);
            Ok(())
        } else if meta.path.is_ident("kind") {
            let value: syn::LitStr = meta.value()?.parse()?;
            let kind_str = value.value();
            attributes.kind = Some(ParameterKind::from_str(&kind_str).ok_or_else(|| {
                syn::Error::new_spanned(
                    &value,
                    format!(
                        "unknown kind '{}'. Valid kinds: db, db_log, db_log_offset, hz, ms, seconds, percent, pan, ratio, linear, semitones, note_number",
                        kind_str
                    ),
                )
            })?);
            Ok(())
        } else if meta.path.is_ident("short_name") {
            let value: syn::LitStr = meta.value()?.parse()?;
            attributes.short_name = Some(value.value());
            Ok(())
        } else if meta.path.is_ident("smoothing") {
            attributes.smoothing = Some(parse_smoothing_spec(&meta)?);
            Ok(())
        } else if meta.path.is_ident("bypass") {
            // bypass can be `bypass` (flag) or `bypass = true`
            if meta.input.peek(syn::Token![=]) {
                let value: syn::LitBool = meta.value()?.parse()?;
                attributes.bypass = value.value();
            } else {
                attributes.bypass = true;
            }
            Ok(())
        } else if meta.path.is_ident("group") {
            let value: syn::LitStr = meta.value()?.parse()?;
            let group = value.value();
            if group.trim().is_empty() {
                return Err(syn::Error::new_spanned(&value, "a group name cannot be empty or blank"));
            }
            if flat_group_const_name(&group).is_none() {
                return Err(syn::Error::new_spanned(
                    &value,
                    format!(
                        "the group \"{group}\" needs a letter or digit: \
                         in a model its constant `PARAMETER_GROUP_...` is named after them"
                    ),
                ));
            }
            attributes.group = Some(group);
            Ok(())
        } else if meta.path.is_ident("step") {
            let expr: syn::Expr = meta.value()?.parse()?;
            let value = match &expr {
                syn::Expr::Lit(lit) => match &lit.lit {
                    syn::Lit::Float(f) => f.base10_parse::<f64>()?,
                    syn::Lit::Int(i) => i.base10_parse::<i64>()? as f64,
                    _ => {
                        return Err(syn::Error::new_spanned(lit, "step must be a number"));
                    }
                },
                syn::Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_)) => {
                    return Err(syn::Error::new_spanned(
                        &expr,
                        "step must be positive",
                    ));
                }
                _ => {
                    return Err(syn::Error::new_spanned(&expr, "step must be a literal number"));
                }
            };
            attributes.step = Some(value);
            Ok(())
        } else {
            Err(meta.error(
                "unknown attribute. Expected: id, name, default, range, kind, short_name, smoothing, bypass, group, step"
            ))
        }
    })?;

    let string_id = string_id.ok_or_else(|| {
        syn::Error::new_spanned(
            attr,
            format!(
                "#[parameter] on field `{}` requires id attribute: #[parameter(id = \"...\")]",
                field_name
            ),
        )
    })?;

    // The id is one segment of the path the value is saved under.
    if string_id.contains('/') {
        return Err(syn::Error::new_spanned(
            attr,
            format!(
                "parameter id '{}' cannot contain '/' (it separates path segments in the saved state)",
                string_id
            ),
        ));
    }

    // Determine parameter type
    let parameter_type = extract_parameter_type(&field.ty).ok_or_else(|| {
        syn::Error::new_spanned(
            &field.ty,
            "#[parameter] can only be used on FloatParameter, IntParameter, BoolParameter, or EnumParameter fields",
        )
    })?;

    // Compute hash
    let hash_id = fnv1a_32(&string_id);

    Ok(ParameterFieldIR {
        field_name,
        parameter_type,
        string_id,
        hash_id,
        span: attr.path().segments[0].ident.span(),
        attributes,
    })
}

/// Parse a default value from `default = <literal>`.
fn parse_default_value(meta: &syn::meta::ParseNestedMeta) -> syn::Result<ParameterDefault> {
    let expr: syn::Expr = meta.value()?.parse()?;
    parse_default_expr(&expr)
}

/// Parse a default value expression.
fn parse_default_expr(expr: &syn::Expr) -> syn::Result<ParameterDefault> {
    match expr {
        syn::Expr::Lit(lit) => match &lit.lit {
            syn::Lit::Float(f) => {
                let value: f64 = f.base10_parse()?;
                Ok(ParameterDefault::Float(value))
            }
            syn::Lit::Int(i) => {
                let value: i64 = i.base10_parse()?;
                Ok(ParameterDefault::Int(value))
            }
            syn::Lit::Bool(b) => Ok(ParameterDefault::Bool(b.value())),
            _ => Err(syn::Error::new_spanned(
                lit,
                "default must be a float, int, or bool literal",
            )),
        },
        syn::Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_)) => {
            if let syn::Expr::Lit(lit) = &*unary.expr {
                match &lit.lit {
                    syn::Lit::Float(f) => {
                        let value: f64 = f.base10_parse()?;
                        Ok(ParameterDefault::Float(-value))
                    }
                    syn::Lit::Int(i) => {
                        let value: i64 = i.base10_parse()?;
                        Ok(ParameterDefault::Int(-value))
                    }
                    _ => Err(syn::Error::new_spanned(
                        unary,
                        "expected float or int literal after -",
                    )),
                }
            } else {
                Err(syn::Error::new_spanned(
                    unary,
                    "expected literal after -",
                ))
            }
        }
        _ => Err(syn::Error::new_spanned(
            expr,
            "default must be a literal value (e.g., 0.0, -12, true)",
        )),
    }
}

/// Parse a range specification from `range = start..=end`.
fn parse_range_spec(meta: &syn::meta::ParseNestedMeta) -> syn::Result<RangeSpec> {
    let expr: syn::ExprRange = meta.value()?.parse().map_err(|_| {
        syn::Error::new(
            meta.path.span(),
            "range must be an inclusive range expression like `-60.0..=12.0`",
        )
    })?;

    let start_expr = expr.start.as_ref().ok_or_else(|| {
        syn::Error::new_spanned(&expr, "range must have a start value")
    })?;
    let end_expr = expr.end.as_ref().ok_or_else(|| {
        syn::Error::new_spanned(&expr, "range must have an end value")
    })?;

    // Verify it's an inclusive range
    if !matches!(expr.limits, syn::RangeLimits::Closed(_)) {
        return Err(syn::Error::new_spanned(
            &expr,
            "range must be inclusive (use ..= not ..)",
        ));
    }

    // Evaluate the range bounds
    let (start, end) = range_eval::eval_float_range(start_expr, end_expr)?;

    Ok(RangeSpec {
        start,
        end,
        span: expr.span(),
    })
}

/// Parse a smoothing specification from `smoothing = "exp:5.0"`.
fn parse_smoothing_spec(meta: &syn::meta::ParseNestedMeta) -> syn::Result<SmoothingSpec> {
    let value: syn::LitStr = meta.value()?.parse()?;
    let s = value.value();
    let span = value.span();

    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 {
        return Err(syn::Error::new(
            span,
            "smoothing must be in format 'exp:5.0' or 'linear:10.0'",
        ));
    }

    let style = SmoothingStyle::from_str(parts[0]).ok_or_else(|| {
        syn::Error::new(
            span,
            "smoothing style must be 'exp' or 'linear'",
        )
    })?;

    let time_ms: f64 = parts[1].parse().map_err(|_| {
        syn::Error::new(span, "invalid time value in smoothing (expected number)")
    })?;

    Ok(SmoothingSpec {
        style,
        time_ms,
        span,
    })
}

/// Parse a field with `#[nested(group = "...")]` attribute.
fn parse_nested_field(field: &Field, attr: &syn::Attribute) -> syn::Result<NestedFieldIR> {
    let field_name = field
        .ident
        .clone()
        .ok_or_else(|| syn::Error::new_spanned(field, "Field must have a name"))?;

    // Parse the attribute using syn 2.x API
    let mut group_name: Option<String> = None;

    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("group") {
            let value: syn::LitStr = meta.value()?.parse()?;
            if value.value().trim().is_empty() {
                return Err(syn::Error::new_spanned(&value, "a group name cannot be empty or blank"));
            }
            group_name = Some(value.value());
            Ok(())
        } else {
            Err(meta.error("expected `group = \"...\"`"))
        }
    })?;

    let group_name = group_name.ok_or_else(|| {
        syn::Error::new_spanned(
            attr,
            format!(
                "#[nested] on field `{}` requires group attribute: #[nested(group = \"...\")]",
                field_name
            ),
        )
    })?;

    Ok(NestedFieldIR {
        field_name,
        field_type: field.ty.clone(),
        group_name,
        span: attr.path().segments[0].ident.span(),
    })
}

/// Extract the parameter type from a type path.
fn extract_parameter_type(ty: &syn::Type) -> Option<ParameterType> {
    let type_name = extract_type_name(ty)?;
    match type_name.as_str() {
        "FloatParameter" => Some(ParameterType::Float),
        "IntParameter" => Some(ParameterType::Int),
        "BoolParameter" => Some(ParameterType::Bool),
        "EnumParameter" => Some(ParameterType::Enum),
        _ => None,
    }
}

/// Extract the simple type name from a type (e.g., `FloatParameter` from `beamer::FloatParameter`).
fn extract_type_name(ty: &syn::Type) -> Option<String> {
    if let syn::Type::Path(type_path) = ty {
        // Get the last segment of the path (e.g., `FloatParameter` from `beamer::FloatParameter`)
        if let Some(segment) = type_path.path.segments.last() {
            return Some(segment.ident.to_string());
        }
    }
    None
}
