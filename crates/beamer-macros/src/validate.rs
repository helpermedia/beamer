//! Semantic validation for the model and group attributes.
//!
//! This module validates the parsed IR for semantic correctness.

use std::collections::HashMap;

use crate::ir::{flat_group_const_name, FieldIR, ParameterDefault, ParameterFieldIR, ParameterKind, ParameterType, ModelIR};

/// Validate the IR for semantic correctness.
pub fn validate(ir: &ModelIR) -> syn::Result<()> {
    check_unique_string_ids(ir)?;
    check_unique_webview_ids(ir)?;
    check_one_event_queue(ir)?;
    check_no_hash_collisions(ir)?;
    check_no_group_id_collisions(ir)?;
    check_unique_group_const_names(ir)?;
    validate_parameter_attributes(ir)?;
    Ok(())
}

/// Check that all string IDs are unique.
///
/// Parameters and `State` fields share one namespace: the id of a field is
/// the path its value is saved under.
fn check_unique_string_ids(ir: &ModelIR) -> syn::Result<()> {
    let mut seen: HashMap<&str, &syn::Ident> = HashMap::new();

    for field in &ir.fields {
        let (id, field_name, span, kind) = match field {
            FieldIR::Parameter(parameter) => (
                parameter.string_id.as_str(),
                &parameter.field_name,
                parameter.span,
                "parameter",
            ),
            FieldIR::State(state) => (
                state.string_id.as_str(),
                &state.field_name,
                state.span,
                "state",
            ),
            FieldIR::Nested(_) | FieldIR::Other(_) | FieldIR::EventQueue(_) | FieldIR::WebView(_) => continue,
        };
        if let Some(first_field) = seen.get(id) {
            return Err(syn::Error::new(
                span,
                format!(
                    "Duplicate {} id \"{}\": already used by field `{}`",
                    kind, id, first_field
                ),
            ));
        }
        seen.insert(id, field_name);
    }

    Ok(())
}

/// Check that the senders and events of the struct have names of their
/// own.
///
/// They share one namespace in the web UI: a value, a stream and an event
/// are each one name there. Parameters and `State` fields have namespaces
/// of their own.
fn check_unique_webview_ids(ir: &ModelIR) -> syn::Result<()> {
    let mut seen: HashMap<&str, &syn::Ident> = HashMap::new();
    for field in ir.webview_fields() {
        if let Some(first_field) = seen.get(field.id.as_str()) {
            return Err(syn::Error::new(
                field.span,
                format!(
                    "Duplicate web UI name \"{}\": already used by field `{}`. A value, a stream \
                     and an event are each one name in the web UI.",
                    field.id, first_field
                ),
            ));
        }
        seen.insert(field.id.as_str(), &field.field_name);
    }
    Ok(())
}

/// Check that the struct has at most one queue of events for the web UI:
/// the editor gets the events of one.
fn check_one_event_queue(ir: &ModelIR) -> syn::Result<()> {
    let mut queues = ir.event_queue_fields();
    let first = queues.next();
    if let (Some(first), Some(second)) = (first, queues.next()) {
        return Err(syn::Error::new_spanned(
            second,
            format!(
                "a model has one `WebViewEventQueue` for the web UI; \
                 `{first}` is it already"
            ),
        ));
    }
    Ok(())
}

/// Check that no two parameter IDs of this struct hash to the same value.
///
/// The id that hosts see is the hash of the whole path of a parameter. Only
/// the root struct knows all paths. This check compares the ids as
/// they are when the struct is the root, which is the common case. The
/// format wrappers check the ids that are really in use, across nested
/// structs, when a plugin instance is created (`check_unique_ids()`).
fn check_no_hash_collisions(ir: &ModelIR) -> syn::Result<()> {
    let mut seen: HashMap<u32, &str> = HashMap::new();

    for field in &ir.fields {
        if let FieldIR::Parameter(parameter) = field {
            if let Some(first_id) = seen.get(&parameter.hash_id) {
                // Hash collision detected
                return Err(syn::Error::new(
                    parameter.span,
                    format!(
                        "Parameter ID hash collision: \"{}\" and \"{}\" both hash to 0x{:08x}. \
                         Rename one of these parameters to avoid the collision.",
                        parameter.string_id, first_id, parameter.hash_id
                    ),
                ));
            }
            seen.insert(parameter.hash_id, &parameter.string_id);
        }
    }

    Ok(())
}

/// Check that the groups of this struct have ids of their own that are
/// not 0, the root group's.
///
/// A group's id is a 31-bit hash of its path: the name of a flat group,
/// the field of a nested group (`beamer_core::parameter_groups::group_id`).
/// This check sees the groups of one struct as if it were the root. The
/// format wrappers check all groups when a plugin instance is created
/// (`check_unique_ids()`).
fn check_no_group_id_collisions(ir: &ModelIR) -> syn::Result<()> {
    // The path of each group with what it is, for the messages.
    let mut groups: Vec<(String, String, proc_macro2::Span)> = Vec::new();
    for field in &ir.fields {
        match field {
            FieldIR::Parameter(parameter) => {
                if let Some(name) = &parameter.attributes.group {
                    if !groups.iter().any(|(path, _, _)| path == name) {
                        groups.push((name.clone(), format!("the flat group \"{}\"", name), parameter.span));
                    }
                }
            }
            FieldIR::Nested(nested) => {
                let field = syn::ext::IdentExt::unraw(&nested.field_name).to_string();
                let label = format!("the nested field `{}`", field);
                groups.push((field, label, nested.span));
            }
            _ => {}
        }
    }

    let mut seen: HashMap<i32, &str> = HashMap::new();
    for (path, label, span) in &groups {
        let id = beamer_utils::fnv1a_31(path);
        if id == 0 {
            return Err(syn::Error::new(
                *span,
                format!("The id of {} is 0, the id of the root group. Rename it.", label),
            ));
        }
        if let Some(first) = seen.get(&id) {
            return Err(syn::Error::new(
                *span,
                format!(
                    "Group ID collision: {} and {} both have the id 0x{:08x}. \
                     Rename one of them (a flat group by its name, a nested group by its field).",
                    label, first, id
                ),
            ));
        }
        seen.insert(id, label);
    }

    Ok(())
}

/// Check that no two flat groups give the same constant name, as "My Group"
/// and "my_group" do (`PARAMETER_GROUP_MY_GROUP`). A nested group has no
/// constants.
fn check_unique_group_const_names(ir: &ModelIR) -> syn::Result<()> {
    if !ir.generate_group_consts {
        return Ok(());
    }
    let mut seen: HashMap<String, &str> = HashMap::new();
    for parameter in ir.parameter_fields() {
        let Some(group) = &parameter.attributes.group else {
            continue;
        };
        // The parser refuses a group without a constant name.
        let Some(const_name) = flat_group_const_name(group) else {
            continue;
        };
        match seen.get(&const_name) {
            Some(first) if *first != group.as_str() => {
                return Err(syn::Error::new(
                    parameter.span,
                    format!(
                        "the groups \"{first}\" and \"{group}\" both give the constant `{const_name}`. \
                         Rename one of them."
                    ),
                ));
            }
            Some(_) => {}
            None => {
                seen.insert(const_name, group);
            }
        }
    }
    Ok(())
}

// =============================================================================
// Declarative Attribute Validation
// =============================================================================

/// Validate declarative attributes on all parameters.
fn validate_parameter_attributes(ir: &ModelIR) -> syn::Result<()> {
    for field in &ir.fields {
        if let FieldIR::Parameter(parameter) = field {
            validate_single_parameter(parameter)?;
        }
    }
    Ok(())
}

/// Validate a single parameter's declarative attributes.
fn validate_single_parameter(parameter: &ParameterFieldIR) -> syn::Result<()> {
    // Validate range ordering
    validate_range_ordering(parameter)?;

    // Validate default is within range
    validate_default_in_range(parameter)?;

    // Validate smoothing time is positive
    validate_smoothing_time(parameter)?;

    // Validate kind/type consistency
    validate_kind_type_consistency(parameter)?;

    // Validate step size constraints
    validate_step_size(parameter)?;

    Ok(())
}

/// Validate that range start < end.
fn validate_range_ordering(parameter: &ParameterFieldIR) -> syn::Result<()> {
    if let Some(range) = &parameter.attributes.range {
        if range.start >= range.end {
            return Err(syn::Error::new(
                range.span,
                format!(
                    "invalid range: start ({}) must be less than end ({})",
                    format_number(range.start, parameter.parameter_type),
                    format_number(range.end, parameter.parameter_type),
                ),
            ));
        }
    }
    Ok(())
}

/// Validate that default value is within the specified range.
fn validate_default_in_range(parameter: &ParameterFieldIR) -> syn::Result<()> {
    // The given range, or the default range of a kind such as percent.
    let range = parameter
        .attributes
        .range
        .as_ref()
        .map(|r| (r.start, r.end))
        .or_else(|| parameter.attributes.kind.and_then(|k| k.default_range()));
    let (default_val, (start, end)) = match (&parameter.attributes.default, range) {
        (Some(d), Some(r)) => (d, r),
        _ => return Ok(()), // Can't validate without both
    };

    let default_f64 = match default_val {
        ParameterDefault::Float(v) => *v,
        ParameterDefault::Int(v) => *v as f64,
        ParameterDefault::Bool(_) => return Ok(()), // Bools don't have ranges
    };

    // Check if default is within range
    if default_f64 < start || default_f64 > end {
        return Err(syn::Error::new(
            parameter.span,
            format!(
                "default value {} is outside range {}..={}",
                format_number(default_f64, parameter.parameter_type),
                format_number(start, parameter.parameter_type),
                format_number(end, parameter.parameter_type),
            ),
        ));
    }

    Ok(())
}

/// Format a number appropriately for the parameter type.
/// FloatParameter shows decimals, IntParameter shows integers.
fn format_number(value: f64, parameter_type: ParameterType) -> String {
    match parameter_type {
        ParameterType::Float => {
            if value.fract() == 0.0 {
                format!("{:.1}", value) // Show at least one decimal: 100.0
            } else {
                format!("{}", value)
            }
        }
        ParameterType::Int => format!("{}", value as i64),
        _ => format!("{}", value),
    }
}

/// Validate that smoothing time is positive.
fn validate_smoothing_time(parameter: &ParameterFieldIR) -> syn::Result<()> {
    if let Some(smoothing) = &parameter.attributes.smoothing {
        if smoothing.time_ms <= 0.0 {
            return Err(syn::Error::new(
                smoothing.span,
                format!(
                    "smoothing time must be positive, got {} ms",
                    smoothing.time_ms
                ),
            ));
        }
    }
    Ok(())
}

/// Validate that kind is appropriate for the parameter type.
fn validate_kind_type_consistency(parameter: &ParameterFieldIR) -> syn::Result<()> {
    let kind = match parameter.attributes.kind {
        Some(k) => k,
        None => return Ok(()), // No kind specified, nothing to validate
    };

    // Check for mismatched kinds
    match (parameter.parameter_type, kind) {
        // Semitones and note_number are for IntParameter
        (ParameterType::Float, ParameterKind::Semitones) => {
            return Err(syn::Error::new(
                parameter.span,
                "kind 'semitones' should be used with IntParameter, not FloatParameter",
            ));
        }
        (ParameterType::Float, ParameterKind::NoteNumber) => {
            return Err(syn::Error::new(
                parameter.span,
                "kind 'note_number' should be used with IntParameter, not FloatParameter",
            ));
        }
        // Float-specific kinds on IntParameter
        (ParameterType::Int, ParameterKind::Db | ParameterKind::Hz | ParameterKind::Ms | ParameterKind::Seconds | ParameterKind::Percent | ParameterKind::Pan | ParameterKind::Ratio) => {
            return Err(syn::Error::new(
                parameter.span,
                format!(
                    "kind '{:?}' should be used with FloatParameter, not IntParameter",
                    kind
                ),
            ));
        }
        // Bool/Enum shouldn't have kinds (except bypass which is handled separately)
        (ParameterType::Bool, _) if !parameter.attributes.bypass => {
            return Err(syn::Error::new(
                parameter.span,
                "BoolParameter should not have a 'kind' attribute",
            ));
        }
        (ParameterType::Enum, _) => {
            return Err(syn::Error::new(
                parameter.span,
                "EnumParameter should not have a 'kind' attribute",
            ));
        }
        _ => {}
    }

    Ok(())
}

/// Validate step size constraints.
fn validate_step_size(parameter: &ParameterFieldIR) -> syn::Result<()> {
    let step = match parameter.attributes.step {
        Some(s) => s,
        None => return Ok(()), // No step configured
    };

    // Step must be positive
    if step <= 0.0 {
        return Err(syn::Error::new(
            parameter.span,
            format!("step must be positive, got {}", step),
        ));
    }

    // Step only makes sense for FloatParameter
    if parameter.parameter_type != ParameterType::Float {
        return Err(syn::Error::new(
            parameter.span,
            "step attribute is only valid for FloatParameter",
        ));
    }

    Ok(())
}
