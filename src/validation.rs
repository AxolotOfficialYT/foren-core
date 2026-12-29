//! HTML constraint validation shared by CSS pseudo-class matching and the JS runtime.
//!
//! The `pattern` attribute is evaluated with a small, linear-time regular
//! expression subset (Thompson NFA simulation), so hostile patterns cannot
//! trigger catastrophic backtracking and a malformed pattern never panics.

use crate::html::{Element, Node};
use crate::url::Url;

/// Maximum accepted `pattern` length (UTF-16/characters).
pub const MAX_PATTERN_CHARS: usize = 1024;
/// Maximum input length fed to the pattern matcher.
pub const MAX_PATTERN_VALUE_CHARS: usize = 10_000;
const MAX_PATTERN_STATES: usize = 4096;
const MAX_REPEAT: usize = 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Validity {
    pub value_missing: bool,
    pub type_mismatch: bool,
    pub pattern_mismatch: bool,
    pub too_long: bool,
    pub too_short: bool,
    pub range_underflow: bool,
    pub range_overflow: bool,
    pub step_mismatch: bool,
    pub bad_input: bool,
    pub custom_error: bool,
}

impl Validity {
    pub fn valid(&self) -> bool {
        !(self.value_missing
            || self.type_mismatch
            || self.pattern_mismatch
            || self.too_long
            || self.too_short
            || self.range_underflow
            || self.range_overflow
            || self.step_mismatch
            || self.bad_input
            || self.custom_error)
    }
}

/// Per-call context that depends on the surrounding tree.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValidationContext {
    /// Effective disabled state (own attribute or disabled fieldset).
    pub disabled: bool,
    /// Whether another radio in the same named group is checked.
    pub radio_group_checked: bool,
    /// Whether the element has a non-empty custom validity error.
    pub custom_error: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ValidationResult {
    /// True when the element is a candidate for constraint validation.
    pub will_validate: bool,
    pub validity: Validity,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RangeState {
    pub has_limits: bool,
    pub in_range: bool,
    pub out_of_range: bool,
}

fn attr_lookup<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_deref().unwrap_or(""))
}

pub fn attr_present(el: &Element, name: &str) -> bool {
    el.attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
}

fn tag_name(el: &Element) -> String {
    el.name.to_ascii_lowercase()
}

/// Normalized input type: unknown/missing types behave as `text`.
pub fn normalized_input_type(el: &Element) -> String {
    if !el.name.eq_ignore_ascii_case("input") {
        return String::new();
    }
    let raw = attr_lookup(el, "type").unwrap_or("").trim().to_ascii_lowercase();
    match raw.as_str() {
        "" => "text".to_string(),
        "hidden" | "text" | "search" | "tel" | "url" | "email" | "password" | "date"
        | "month" | "week" | "time" | "datetime-local" | "number" | "range" | "color"
        | "checkbox" | "radio" | "file" | "submit" | "image" | "reset" | "button" => raw,
        _ => "text".to_string(),
    }
}

fn is_barred_input_type(ty: &str) -> bool {
    matches!(ty, "hidden" | "submit" | "image" | "reset" | "button")
}

fn supports_readonly(ty: &str) -> bool {
    matches!(
        ty,
        "text"
            | "search"
            | "url"
            | "tel"
            | "email"
            | "password"
            | "date"
            | "month"
            | "week"
            | "time"
            | "datetime-local"
            | "number"
    )
}

fn is_text_like(ty: &str) -> bool {
    matches!(ty, "text" | "search" | "tel" | "url" | "email" | "password")
}

/// Whether `:required` / `:optional` apply to this element.
pub fn required_applicable(el: &Element) -> bool {
    match tag_name(el).as_str() {
        "select" | "textarea" => true,
        "input" => !is_barred_input_type(&normalized_input_type(el)),
        _ => false,
    }
}

fn will_validate_internal(el: &Element, ctx: &ValidationContext) -> bool {
    let tag = tag_name(el);
    let candidate = match tag.as_str() {
        "input" => !is_barred_input_type(&normalized_input_type(el)),
        "select" | "textarea" => true,
        _ => false,
    };
    if !candidate {
        return false;
    }
    if ctx.disabled || attr_present(el, "disabled") {
        return false;
    }
    let readonly = match tag.as_str() {
        "input" => {
            attr_present(el, "readonly") && supports_readonly(&normalized_input_type(el))
        }
        "textarea" => attr_present(el, "readonly"),
        _ => false,
    };
    !readonly
}

pub fn will_validate(el: &Element, ctx: &ValidationContext) -> bool {
    will_validate_internal(el, ctx)
}

/// Whether any radio button in the same named group (scoped to `root`) is checked.
pub fn radio_group_checked(el: &Element, root: &Element) -> bool {
    if !el.name.eq_ignore_ascii_case("input")
        || normalized_input_type(el) != "radio"
    {
        return false;
    }
    let name = attr_lookup(el, "name").unwrap_or("");
    if name.is_empty() {
        return attr_present(el, "checked");
    }
    let mut stack: Vec<&Element> = vec![root];
    while let Some(node) = stack.pop() {
        if node.name.eq_ignore_ascii_case("input")
            && normalized_input_type(node) == "radio"
            && attr_lookup(node, "name").unwrap_or("") == name
            && attr_present(node, "checked")
        {
            return true;
        }
        for child in &node.children {
            if let Node::Element(e) = child {
                stack.push(e);
            }
        }
    }
    false
}

/// Evaluate all constraint-validation flags for a form control.
pub fn validate_element(el: &Element, ctx: &ValidationContext) -> ValidationResult {
    let will_validate = will_validate_internal(el, ctx);
    if !will_validate {
        return ValidationResult {
            will_validate: false,
            validity: Validity::default(),
        };
    }
    let tag = tag_name(el);
    let mut validity = Validity {
        custom_error: ctx.custom_error,
        ..Default::default()
    };
    match tag.as_str() {
        "input" => validate_input(el, ctx, &mut validity),
        "textarea" => validate_textarea(el, &mut validity),
        "select" => validate_select(el, &mut validity),
        _ => {}
    }
    ValidationResult {
        will_validate,
        validity,
    }
}

fn validate_input(el: &Element, ctx: &ValidationContext, v: &mut Validity) {
    let ty = normalized_input_type(el);
    let required = attr_present(el, "required");
    match ty.as_str() {
        "checkbox" => {
            if required && !attr_present(el, "checked") {
                v.value_missing = true;
            }
        }
        "radio" => {
            if required && !attr_present(el, "checked") && !ctx.radio_group_checked {
                v.value_missing = true;
            }
        }
        "hidden" | "submit" | "image" | "reset" | "button" | "color" => {}
        "file" => {
            let raw = attr_lookup(el, "value").unwrap_or("");
            if required && raw.is_empty() {
                v.value_missing = true;
            }
        }
        "range" => {
            let (min, max) = range_limits(el, &ty);
            let raw = attr_lookup(el, "value").unwrap_or("");
            let num = if raw.trim().is_empty() {
                (min + max) / 2.0
            } else {
                match parse_html_float(raw) {
                    Some(n) => n,
                    None => {
                        v.bad_input = true;
                        return;
                    }
                }
            };
            if num < min {
                v.range_underflow = true;
            }
            if num > max {
                v.range_overflow = true;
            }
            apply_number_step(el, v, num, min);
        }
        "number" => {
            let raw = attr_lookup(el, "value").unwrap_or("");
            let trimmed = raw.trim();
            if required && trimmed.is_empty() {
                v.value_missing = true;
            }
            if trimmed.is_empty() {
                return;
            }
            let Some(num) = parse_html_float(trimmed) else {
                v.bad_input = true;
                return;
            };
            let min = attr_lookup(el, "min").and_then(parse_html_float);
            let max = attr_lookup(el, "max").and_then(parse_html_float);
            if let Some(min) = min {
                if num < min {
                    v.range_underflow = true;
                }
            }
            if let Some(max) = max {
                if num > max {
                    v.range_overflow = true;
                }
            }
            apply_number_step(el, v, num, min.unwrap_or(0.0));
        }
        "date" => {
            let raw = attr_lookup(el, "value").unwrap_or("");
            let trimmed = raw.trim();
            if required && trimmed.is_empty() {
                v.value_missing = true;
            }
            if trimmed.is_empty() {
                return;
            }
            let Some((days, _canon)) = parse_date_days(trimmed) else {
                v.bad_input = true;
                return;
            };
            let min_days = attr_lookup(el, "min").and_then(|s| parse_date_days(s.trim()).map(|d| d.0));
            let max_days = attr_lookup(el, "max").and_then(|s| parse_date_days(s.trim()).map(|d| d.0));
            if let Some(min) = min_days {
                if days < min {
                    v.range_underflow = true;
                }
            }
            if let Some(max) = max_days {
                if days > max {
                    v.range_overflow = true;
                }
            }
            apply_date_step(el, v, days, min_days);
        }
        "month" | "week" | "time" | "datetime-local" => {
            validate_dateish(el, &ty, required, v);
        }
        _ => {
            // Text-like inputs: text, search, tel, url, email, password.
            let raw = attr_lookup(el, "value").unwrap_or("");
            if required && raw.is_empty() {
                v.value_missing = true;
            }
            if raw.is_empty() {
                return;
            }
            if ty == "email" && !valid_email(raw, attr_present(el, "multiple")) {
                v.type_mismatch = true;
            }
            if ty == "url" && !valid_url(raw) {
                v.type_mismatch = true;
            }
            if is_text_like(&ty) {
                if let Some(pattern) = attr_lookup(el, "pattern") {
                    if let Some(false) = safe_pattern_match(pattern, raw) {
                        v.pattern_mismatch = true;
                    }
                }
                apply_length(el, raw, v);
            }
        }
    }
}

fn validate_dateish(el: &Element, ty: &str, required: bool, v: &mut Validity) {
    let raw = attr_lookup(el, "value").unwrap_or("");
    let trimmed = raw.trim();
    if required && trimmed.is_empty() {
        v.value_missing = true;
    }
    if trimmed.is_empty() {
        return;
    }
    let Some(value) = normalize_dateish(ty, trimmed) else {
        v.bad_input = true;
        return;
    };
    let min = attr_lookup(el, "min").and_then(|s| normalize_dateish(ty, s.trim()));
    let max = attr_lookup(el, "max").and_then(|s| normalize_dateish(ty, s.trim()));
    if let Some(min) = &min {
        if value < *min {
            v.range_underflow = true;
        }
    }
    if let Some(max) = &max {
        if value > *max {
            v.range_overflow = true;
        }
    }
}

fn validate_textarea(el: &Element, v: &mut Validity) {
    let raw = el.text_content();
    if attr_present(el, "required") && raw.is_empty() {
        v.value_missing = true;
    }
    if !raw.is_empty() {
        apply_length(el, &raw, v);
    }
}

fn validate_select(el: &Element, v: &mut Validity) {
    let mut options: Vec<&Element> = Vec::new();
    collect_options(el, &mut options);
    let multiple = attr_present(el, "multiple");
    let mut values: Vec<String> = Vec::new();
    for opt in &options {
        if attr_present(opt, "selected") && !attr_present(opt, "disabled") {
            values.push(option_value(opt));
        }
    }
    if !multiple && values.is_empty() {
        if let Some(first) = options.iter().find(|o| !attr_present(o, "disabled")) {
            values.push(option_value(first));
        }
    }
    if attr_present(el, "required") {
        let missing = if multiple {
            values.is_empty() || values.iter().all(|v| v.is_empty())
        } else {
            values.first().map(|v| v.is_empty()).unwrap_or(true)
        };
        if missing {
            v.value_missing = true;
        }
    }
}

fn collect_options<'a>(el: &'a Element, out: &mut Vec<&'a Element>) {
    for child in &el.children {
        if let Node::Element(e) = child {
            if e.name.eq_ignore_ascii_case("option") {
                out.push(e);
            } else if e.name.eq_ignore_ascii_case("optgroup") {
                collect_options(e, out);
            }
        }
    }
}

fn option_value(opt: &Element) -> String {
    attr_lookup(opt, "value")
        .map(|s| s.to_string())
        .unwrap_or_else(|| opt.text_content())
}

fn apply_length(el: &Element, raw: &str, v: &mut Validity) {
    let len = raw.encode_utf16().count();
    if let Some(max) = attr_lookup(el, "maxlength").and_then(parse_nonneg_int) {
        if len > max {
            v.too_long = true;
        }
    }
    if let Some(min) = attr_lookup(el, "minlength").and_then(parse_nonneg_int) {
        if len > 0 && len < min {
            v.too_short = true;
        }
    }
}

fn apply_number_step(el: &Element, v: &mut Validity, num: f64, base: f64) {
    let step = match attr_lookup(el, "step").map(str::trim) {
        Some(s) if s.eq_ignore_ascii_case("any") => return,
        Some(s) => parse_html_float(s).filter(|n| *n > 0.0).unwrap_or(1.0),
        None => 1.0,
    };
    let q = (num - base) / step;
    let diff = (q - q.round()).abs();
    if diff > 1e-6 * q.abs().max(1.0) {
        v.step_mismatch = true;
    }
}

fn apply_date_step(el: &Element, v: &mut Validity, days: i64, min_days: Option<i64>) {
    let step = match attr_lookup(el, "step").map(str::trim) {
        Some(s) if s.eq_ignore_ascii_case("any") => return,
        Some(s) => parse_html_float(s).filter(|n| *n > 0.0).unwrap_or(1.0),
        None => 1.0,
    };
    let base = min_days.unwrap_or(0) as f64;
    let q = (days as f64 - base) / step;
    let diff = (q - q.round()).abs();
    if diff > 1e-6 * q.abs().max(1.0) {
        v.step_mismatch = true;
    }
}

fn range_limits(el: &Element, ty: &str) -> (f64, f64) {
    if ty == "range" {
        let min = attr_lookup(el, "min")
            .and_then(parse_html_float)
            .unwrap_or(0.0);
        let max = attr_lookup(el, "max")
            .and_then(parse_html_float)
            .unwrap_or(100.0);
        (min, max)
    } else {
        (
            attr_lookup(el, "min")
                .and_then(parse_html_float)
                .unwrap_or(f64::NEG_INFINITY),
            attr_lookup(el, "max")
                .and_then(parse_html_float)
                .unwrap_or(f64::INFINITY),
        )
    }
}

/// `:in-range` / `:out-of-range` state, independent of candidate validity.
pub fn range_state(el: &Element) -> RangeState {
    if !el.name.eq_ignore_ascii_case("input") {
        return RangeState::default();
    }
    let ty = normalized_input_type(el);
    match ty.as_str() {
        "range" => {
            let (min, max) = range_limits(el, "range");
            let raw = attr_lookup(el, "value").unwrap_or("");
            let num = if raw.trim().is_empty() {
                (min + max) / 2.0
            } else {
                match parse_html_float(raw) {
                    Some(n) => n,
                    None => {
                        return RangeState {
                            has_limits: true,
                            in_range: false,
                            out_of_range: false,
                        }
                    }
                }
            };
            let out = num < min || num > max;
            RangeState {
                has_limits: true,
                in_range: !out,
                out_of_range: out,
            }
        }
        "number" => {
            let min = attr_lookup(el, "min").and_then(parse_html_float);
            let max = attr_lookup(el, "max").and_then(parse_html_float);
            if min.is_none() && max.is_none() {
                return RangeState::default();
            }
            let raw = attr_lookup(el, "value").unwrap_or("");
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return RangeState {
                    has_limits: true,
                    in_range: true,
                    out_of_range: false,
                };
            }
            let Some(num) = parse_html_float(trimmed) else {
                return RangeState {
                    has_limits: true,
                    in_range: false,
                    out_of_range: false,
                };
            };
            let under = min.map_or(false, |m| num < m);
            let over = max.map_or(false, |m| num > m);
            RangeState {
                has_limits: true,
                in_range: !under && !over,
                out_of_range: under || over,
            }
        }
        "date" => {
            let min = attr_lookup(el, "min").and_then(|s| parse_date_days(s.trim()).map(|d| d.0));
            let max = attr_lookup(el, "max").and_then(|s| parse_date_days(s.trim()).map(|d| d.0));
            if min.is_none() && max.is_none() {
                return RangeState::default();
            }
            let raw = attr_lookup(el, "value").unwrap_or("");
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return RangeState {
                    has_limits: true,
                    in_range: true,
                    out_of_range: false,
                };
            }
            let Some((days, _)) = parse_date_days(trimmed) else {
                return RangeState {
                    has_limits: true,
                    in_range: false,
                    out_of_range: false,
                };
            };
            let under = min.map_or(false, |m| days < m);
            let over = max.map_or(false, |m| days > m);
            RangeState {
                has_limits: true,
                in_range: !under && !over,
                out_of_range: under || over,
            }
        }
        "month" | "week" | "time" | "datetime-local" => {
            let min = attr_lookup(el, "min").and_then(|s| normalize_dateish(&ty, s.trim()));
            let max = attr_lookup(el, "max").and_then(|s| normalize_dateish(&ty, s.trim()));
            if min.is_none() && max.is_none() {
                return RangeState::default();
            }
            let raw = attr_lookup(el, "value").unwrap_or("");
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return RangeState {
                    has_limits: true,
                    in_range: true,
                    out_of_range: false,
                };
            }
            let Some(value) = normalize_dateish(&ty, trimmed) else {
                return RangeState {
                    has_limits: true,
                    in_range: false,
                    out_of_range: false,
                };
            };
            let under = min.as_ref().map_or(false, |m| value < *m);
            let over = max.as_ref().map_or(false, |m| value > *m);
            RangeState {
                has_limits: true,
                in_range: !under && !over,
                out_of_range: under || over,
            }
        }
        _ => RangeState::default(),
    }
}

/// Human-readable validation message for the first failing constraint.
pub fn failure_message(el: &Element, v: &Validity) -> String {
    if v.custom_error {
        return "Invalid value.".to_string();
    }
    if v.value_missing {
        return match tag_name(el).as_str() {
            "select" => "Please select an item in the list.".to_string(),
            _ => match normalized_input_type(el).as_str() {
                "checkbox" => "Please check this box if you want to proceed.".to_string(),
                "radio" => "Please select one of these options.".to_string(),
                _ => "Please fill out this field.".to_string(),
            },
        };
    }
    if v.type_mismatch {
        return match normalized_input_type(el).as_str() {
            "email" => "Please enter an email address.".to_string(),
            "url" => "Please enter a URL.".to_string(),
            _ => "Please enter a valid value.".to_string(),
        };
    }
    if v.pattern_mismatch {
        return "Please match the requested format.".to_string();
    }
    if v.too_long {
        let max = attr_lookup(el, "maxlength")
            .and_then(parse_nonneg_int)
            .unwrap_or(0);
        let len = if tag_name(el) == "textarea" {
            el.text_content().encode_utf16().count()
        } else {
            attr_lookup(el, "value")
                .unwrap_or("")
                .encode_utf16()
                .count()
        };
        return format!(
            "Please shorten this text to {max} characters or less (you are currently using {len} characters)."
        );
    }
    if v.too_short {
        let min = attr_lookup(el, "minlength")
            .and_then(parse_nonneg_int)
            .unwrap_or(0);
        let len = if tag_name(el) == "textarea" {
            el.text_content().encode_utf16().count()
        } else {
            attr_lookup(el, "value")
                .unwrap_or("")
                .encode_utf16()
                .count()
        };
        return format!(
            "Please lengthen this text to {min} characters or more (you are currently using {len} characters)."
        );
    }
    if v.range_underflow {
        let min = attr_lookup(el, "min").unwrap_or("");
        return format!("Value must be greater than or equal to {min}.");
    }
    if v.range_overflow {
        let max = attr_lookup(el, "max").unwrap_or("");
        return format!("Value must be less than or equal to {max}.");
    }
    if v.step_mismatch {
        return "Please enter a valid value.".to_string();
    }
    if v.bad_input {
        return match normalized_input_type(el).as_str() {
            "number" => "Please enter a number.".to_string(),
            _ => "Please enter a valid value.".to_string(),
        };
    }
    String::new()
}

// ---------------------------------------------------------------------------
// Attribute / syntax helpers
// ---------------------------------------------------------------------------

fn parse_nonneg_int(s: &str) -> Option<usize> {
    let t = s.trim();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    t.parse::<u64>().ok().map(|n| n.min(10_000_000) as usize)
}

pub fn parse_html_float(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = 0usize;
    if matches!(bytes.get(i), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let mut digits = false;
    while matches!(bytes.get(i), Some(b'0'..=b'9')) {
        digits = true;
        i += 1;
    }
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        while matches!(bytes.get(i), Some(b'0'..=b'9')) {
            digits = true;
            i += 1;
        }
    }
    if !digits {
        return None;
    }
    if matches!(bytes.get(i), Some(b'e') | Some(b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+') | Some(b'-')) {
            i += 1;
        }
        let exp_start = i;
        while matches!(bytes.get(i), Some(b'0'..=b'9')) {
            i += 1;
        }
        if i == exp_start {
            return None;
        }
    }
    if i != bytes.len() {
        return None;
    }
    let value: f64 = s.parse().ok()?;
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

fn valid_email(value: &str, multiple: bool) -> bool {
    if multiple {
        let mut any = false;
        for part in value.split(',') {
            let token = part.trim();
            if token.is_empty() {
                return false;
            }
            any = true;
            if !valid_single_email(token) {
                return false;
            }
        }
        any
    } else {
        valid_single_email(value.trim())
    }
}

fn valid_single_email(value: &str) -> bool {
    if value.is_empty() || value.len() > 320 {
        return false;
    }
    let Some((local, domain)) = value.rsplit_once('@') else {
        return false;
    };
    if local.is_empty() || local.len() > 64 || local.contains('@') {
        return false;
    }
    let local_ok = local.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(
                c,
                '.' | '!' | '#' | '$' | '%' | '&' | '\'' | '*' | '+' | '/' | '=' | '?' | '^'
                    | '_' | '`' | '{' | '|' | '}' | '~' | '-'
            )
    });
    if !local_ok {
        return false;
    }
    if domain.is_empty() || domain.len() > 255 || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        let bytes = label.as_bytes();
        if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
            return false;
        }
        if !bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
        {
            return false;
        }
    }
    true
}

fn valid_url(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 {
        return false;
    }
    Url::parse(trimmed).is_ok()
}

// ---------------------------------------------------------------------------
// Date / time helpers
// ---------------------------------------------------------------------------

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Days since 1970-01-01 plus canonical `YYYY-MM-DD`.
fn parse_date_days(input: &str) -> Option<(i64, String)> {
    let mut parts = input.split('-');
    let year_s = parts.next()?;
    let month_s = parts.next()?;
    let day_s = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if year_s.len() < 4 || !year_s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if month_s.len() != 2 || day_s.len() != 2 {
        return None;
    }
    let year: i64 = year_s.parse().ok()?;
    let month: i64 = month_s.parse().ok()?;
    let day: i64 = day_s.parse().ok()?;
    if year <= 0 || !(1..=12).contains(&month) {
        return None;
    }
    if day < 1 || day > days_in_month(year, month) {
        return None;
    }
    // Howard Hinnant's civil-from-days inverse.
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let canon = format!("{year:04}-{month:02}-{day:02}");
    Some((days, canon))
}

fn parse_time_parts(input: &str) -> Option<String> {
    let (whole, frac) = match input.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (input, None),
    };
    if let Some(f) = frac {
        if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    let mut parts = whole.split(':');
    let h = parts.next()?;
    let m = parts.next()?;
    let s = parts.next();
    if parts.next().is_some() {
        return None;
    }
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    if let Some(sec) = s {
        if sec.len() != 2 {
            return None;
        }
    }
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    let s_val: u32 = match s {
        Some(sec) => sec.parse().ok()?,
        None => 0,
    };
    if h > 23 || m > 59 || s_val > 59 {
        return None;
    }
    let mut canon = format!("{h:02}:{m:02}");
    if let Some(sec) = s {
        canon.push(':');
        canon.push_str(sec);
        if let Some(f) = frac {
            canon.push('.');
            canon.push_str(f);
        }
    }
    Some(canon)
}

fn normalize_dateish(ty: &str, input: &str) -> Option<String> {
    match ty {
        "date" => parse_date_days(input).map(|(_, c)| c),
        "month" => {
            let (y, m) = input.split_once('-')?;
            if y.len() < 4 || !y.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            if m.len() != 2 || !m.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let year: i64 = y.parse().ok()?;
            let month: i64 = m.parse().ok()?;
            if year <= 0 || !(1..=12).contains(&month) {
                return None;
            }
            Some(format!("{year:04}-{month:02}"))
        }
        "week" => {
            let (y, w) = input.split_once(['W', 'w'])?;
            let Some(y) = y.strip_suffix('-') else {
                return None;
            };
            if y.len() < 4 || !y.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            if w.len() != 2 || !w.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let year: i64 = y.parse().ok()?;
            let week: i64 = w.parse().ok()?;
            if year <= 0 || !(1..=53).contains(&week) {
                return None;
            }
            Some(format!("{year:04}-W{week:02}"))
        }
        "time" => parse_time_parts(input),
        "datetime-local" => {
            let idx = input.find(['T', 't', ' '])?;
            let date = &input[..idx];
            let time = &input[idx + 1..];
            let (_, canon_date) = parse_date_days(date)?;
            let canon_time = parse_time_parts(time)?;
            Some(format!("{canon_date}T{canon_time}"))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Safe regular-expression subset for the `pattern` attribute
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Re {
    Empty,
    Char(char),
    Any,
    Class {
        neg: bool,
        ranges: Vec<(char, char)>,
    },
    AssertStart,
    AssertEnd,
    AssertWord(bool),
    Seq(Vec<Re>),
    Alt(Vec<Re>),
    Repeat(Box<Re>, usize, Option<usize>),
}

enum ClassAtom {
    Single(char),
    Ranges(Vec<(char, char)>),
}

/// Returns `None` when the pattern is invalid/unsupported, otherwise whether
/// the whole `value` matches. The matcher runs in linear time in the input
/// length and caps both pattern and input sizes.
pub fn safe_pattern_match(pattern: &str, value: &str) -> Option<bool> {
    let pattern_chars = pattern.chars().count();
    if pattern_chars == 0 || pattern_chars > MAX_PATTERN_CHARS {
        if pattern_chars == 0 {
            return Some(value.is_empty());
        }
        return None;
    }
    let value_chars: Vec<char> = value.chars().take(MAX_PATTERN_VALUE_CHARS + 1).collect();
    if value_chars.len() > MAX_PATTERN_VALUE_CHARS {
        return Some(false);
    }
    let mut parser = PatParser::new(pattern);
    let ast = match parser.parse() {
        Some(a) => a,
        None => return None,
    };
    let mut insts: Vec<Inst> = Vec::new();
    let frag = match compile_re(&ast, &mut insts) {
        Some(f) => f,
        None => return None,
    };
    if insts.len() >= MAX_PATTERN_STATES {
        return None;
    }
    let match_pc = insts.len();
    insts.push(Inst::Match);
    patch_insts(&mut insts, &frag.outs, match_pc);
    match run_vm(&insts, &value_chars, frag.start) {
        true => Some(true),
        false => Some(false),
    }
}

fn run_vm(insts: &[Inst], chars: &[char], start: usize) -> bool {
    let len = chars.len();
    let mut seen = vec![0u32; insts.len()];
    let mut generation: u32 = 0;
    let mut starts: Vec<usize> = vec![start];
    for pos in 0..=len {
        generation = generation.wrapping_add(1);
        let mut consuming: Vec<usize> = Vec::new();
        let mut matched = false;
        for &st in &starts {
            add_thread(
                insts,
                st,
                pos,
                chars,
                &mut seen,
                generation,
                &mut consuming,
                &mut matched,
            );
        }
        if pos == len {
            if matched {
                return true;
            }
            return false;
        }
        let ch = chars[pos];
        let mut next_starts: Vec<usize> = Vec::new();
        for pc in consuming {
            let ok = match &insts[pc] {
                Inst::Char(c, _) => *c == ch,
                Inst::Any(_) => !matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}'),
                Inst::Class { neg, ranges, .. } => {
                    let inside = ranges.iter().any(|(lo, hi)| ch >= *lo && ch <= *hi);
                    if *neg {
                        !inside
                    } else {
                        inside
                    }
                }
                _ => false,
            };
            if ok {
                match &insts[pc] {
                    Inst::Char(_, n) | Inst::Any(n) | Inst::Class { next: n, .. } => {
                        next_starts.push(*n);
                    }
                    _ => {}
                }
            }
        }
        if next_starts.is_empty() {
            return false;
        }
        starts = next_starts;
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn add_thread(
    insts: &[Inst],
    start: usize,
    pos: usize,
    chars: &[char],
    seen: &mut [u32],
    generation: u32,
    consuming: &mut Vec<usize>,
    matched: &mut bool,
) {
    let len = chars.len();
    let mut stack: Vec<usize> = vec![start];
    while let Some(pc) = stack.pop() {
        if pc >= insts.len() || seen[pc] == generation {
            continue;
        }
        seen[pc] = generation;
        match &insts[pc] {
            Inst::Jump(n) => stack.push(*n),
            Inst::Split(a, b) => {
                stack.push(*b);
                stack.push(*a);
            }
            Inst::AssertStart(n) => {
                if pos == 0 {
                    stack.push(*n);
                }
            }
            Inst::AssertEnd(n) => {
                if pos == len {
                    stack.push(*n);
                }
            }
            Inst::AssertWord { positive, next } => {
                let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
                let prev_word = pos > 0 && is_word(chars[pos - 1]);
                let next_word = pos < len && is_word(chars[pos]);
                let boundary = prev_word != next_word;
                if boundary == *positive {
                    stack.push(*next);
                }
            }
            Inst::Match => *matched = true,
            Inst::Char(..) | Inst::Any(_) | Inst::Class { .. } => consuming.push(pc),
        }
    }
}

struct PatParser {
    chars: Vec<char>,
    pos: usize,
    depth: usize,
}

impl PatParser {
    fn new(pattern: &str) -> Self {
        Self {
            chars: pattern.chars().collect(),
            pos: 0,
            depth: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn parse(&mut self) -> Option<Re> {
        let re = self.parse_alt()?;
        if self.pos != self.chars.len() {
            return None;
        }
        Some(re)
    }

    fn parse_alt(&mut self) -> Option<Re> {
        self.depth += 1;
        if self.depth > 128 {
            return None;
        }
        let mut alts = vec![self.parse_seq()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            alts.push(self.parse_seq()?);
        }
        self.depth -= 1;
        if alts.len() == 1 {
            Some(alts.pop().unwrap())
        } else {
            Some(Re::Alt(alts))
        }
    }

    fn parse_seq(&mut self) -> Option<Re> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == ')' || c == '|' {
                break;
            }
            let atom = self.parse_atom()?;
            let atom = self.parse_quantifier(atom)?;
            items.push(atom);
        }
        if items.is_empty() {
            Some(Re::Empty)
        } else if items.len() == 1 {
            Some(items.pop().unwrap())
        } else {
            Some(Re::Seq(items))
        }
    }

    fn parse_quantifier(&mut self, atom: Re) -> Option<Re> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0usize, None)
            }
            Some('+') => {
                self.pos += 1;
                (1usize, None)
            }
            Some('?') => {
                self.pos += 1;
                (0usize, Some(1usize))
            }
            Some('{') => match self.try_braces() {
                Some(q) => q,
                None => return Some(atom),
            },
            _ => return Some(atom),
        };
        // Reject stacked quantifiers such as `a**`.
        if matches!(self.peek(), Some('*') | Some('+') | Some('?')) {
            return None;
        }
        // Lazy/possessive suffix is accepted and treated as greedy.
        if self.peek() == Some('?') {
            self.pos += 1;
        }
        Some(Re::Repeat(Box::new(atom), min, max))
    }

    fn try_braces(&mut self) -> Option<(usize, Option<usize>)> {
        let save = self.pos;
        if self.next() != Some('{') {
            self.pos = save;
            return None;
        }
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == start {
            self.pos = save;
            return None;
        }
        let min_s: String = self.chars[start..self.pos].iter().collect();
        let min: usize = min_s.parse().ok()?;
        if min > MAX_REPEAT {
            self.pos = save;
            return None;
        }
        let max = if self.peek() == Some(',') {
            self.pos += 1;
            let mstart = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == mstart {
                None
            } else {
                let ms: String = self.chars[mstart..self.pos].iter().collect();
                let m: usize = ms.parse().ok()?;
                if m > MAX_REPEAT || m < min {
                    return None;
                }
                Some(m)
            }
        } else {
            Some(min)
        };
        if self.next() != Some('}') {
            self.pos = save;
            return None;
        }
        Some((min, max))
    }

    fn parse_atom(&mut self) -> Option<Re> {
        let c = self.next()?;
        match c {
            '(' => {
                if self.peek() == Some('?') {
                    if self.chars.get(self.pos + 1) == Some(&':') {
                        self.pos += 2;
                    } else {
                        // Look-ahead/look-behind/named groups are unsupported.
                        return None;
                    }
                }
                let inner = self.parse_alt()?;
                if self.next() != Some(')') {
                    return None;
                }
                Some(inner)
            }
            '[' => self.parse_class(),
            '.' => Some(Re::Any),
            '^' => Some(Re::AssertStart),
            '$' => Some(Re::AssertEnd),
            '\\' => self.parse_escape(),
            '*' | '+' | '?' => None,
            other => Some(Re::Char(other)),
        }
    }

    fn parse_escape(&mut self) -> Option<Re> {
        let c = self.next()?;
        Some(match c {
            'd' => Re::Class {
                neg: false,
                ranges: vec![('0', '9')],
            },
            'D' => Re::Class {
                neg: true,
                ranges: vec![('0', '9')],
            },
            'w' => Re::Class {
                neg: false,
                ranges: word_ranges(),
            },
            'W' => Re::Class {
                neg: true,
                ranges: word_ranges(),
            },
            's' => Re::Class {
                neg: false,
                ranges: space_ranges(),
            },
            'S' => Re::Class {
                neg: true,
                ranges: space_ranges(),
            },
            'n' => Re::Char('\n'),
            'r' => Re::Char('\r'),
            't' => Re::Char('\t'),
            'f' => Re::Char('\u{0c}'),
            'v' => Re::Char('\u{0b}'),
            'b' => Re::AssertWord(true),
            'B' => Re::AssertWord(false),
            'x' => Re::Char(self.parse_hex(2)?),
            'u' => Re::Char(self.parse_hex(4)?),
            other => Re::Char(other),
        })
    }

    fn parse_hex(&mut self, count: usize) -> Option<char> {
        let mut value: u32 = 0;
        for _ in 0..count {
            let c = self.next()?;
            let digit = c.to_digit(16)?;
            value = value * 16 + digit;
        }
        char::from_u32(value)
    }

    fn parse_class(&mut self) -> Option<Re> {
        let neg = if self.peek() == Some('^') {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            let Some(c) = self.peek() else {
                return None;
            };
            if c == ']' && !first {
                self.pos += 1;
                break;
            }
            first = false;
            let atom = self.parse_class_atom()?;
            if let ClassAtom::Single(lo) = atom {
                if self.peek() == Some('-') {
                    let after = self.chars.get(self.pos + 1).copied();
                    if after.is_some() && after != Some(']') {
                        self.pos += 1; // consume '-'
                        let hi = match self.parse_class_atom()? {
                            ClassAtom::Single(h) => h,
                            ClassAtom::Ranges(_) => return None,
                        };
                        if lo > hi {
                            return None;
                        }
                        ranges.push((lo, hi));
                        continue;
                    }
                }
                ranges.push((lo, lo));
            } else if let ClassAtom::Ranges(rs) = atom {
                ranges.extend(rs);
            }
        }
        if ranges.is_empty() {
            return None;
        }
        Some(Re::Class { neg, ranges })
    }

    fn parse_class_atom(&mut self) -> Option<ClassAtom> {
        let c = self.next()?;
        if c != '\\' {
            return Some(ClassAtom::Single(c));
        }
        let e = self.next()?;
        Some(match e {
            'd' => ClassAtom::Ranges(vec![('0', '9')]),
            'D' => ClassAtom::Ranges(complement_ranges(&vec![('0', '9')])),
            'w' => ClassAtom::Ranges(word_ranges()),
            'W' => ClassAtom::Ranges(complement_ranges(&word_ranges())),
            's' => ClassAtom::Ranges(space_ranges()),
            'S' => ClassAtom::Ranges(complement_ranges(&space_ranges())),
            'n' => ClassAtom::Single('\n'),
            'r' => ClassAtom::Single('\r'),
            't' => ClassAtom::Single('\t'),
            'f' => ClassAtom::Single('\u{0c}'),
            'v' => ClassAtom::Single('\u{0b}'),
            'b' => ClassAtom::Single('\u{08}'),
            'x' => ClassAtom::Single(self.parse_hex(2)?),
            'u' => ClassAtom::Single(self.parse_hex(4)?),
            other => ClassAtom::Single(other),
        })
    }
}

fn word_ranges() -> Vec<(char, char)> {
    vec![('0', '9'), ('A', 'Z'), ('_', '_'), ('a', 'z')]
}

fn space_ranges() -> Vec<(char, char)> {
    vec![('\u{09}', '\u{0d}'), ('\u{20}', '\u{20}')]
}

fn complement_ranges(ranges: &[(char, char)]) -> Vec<(char, char)> {
    let mut sorted = ranges.to_vec();
    sorted.sort_by_key(|r| r.0);
    let mut out = Vec::new();
    let mut next = char::MIN;
    for (lo, hi) in sorted {
        if lo > next {
            out.push((next, char::from_u32(lo as u32 - 1).unwrap_or(next)));
        }
        let after = char::from_u32(hi as u32 + 1);
        match after {
            Some(a) if a > next => next = a,
            None => return out,
            _ => {}
        }
    }
    if next <= char::MAX {
        out.push((next, char::MAX));
    }
    out
}

#[derive(Clone, Debug)]
enum Inst {
    Char(char, usize),
    Any(usize),
    Class {
        neg: bool,
        ranges: Vec<(char, char)>,
        next: usize,
    },
    AssertStart(usize),
    AssertEnd(usize),
    AssertWord {
        positive: bool,
        next: usize,
    },
    Split(usize, usize),
    Jump(usize),
    Match,
}

struct Frag {
    start: usize,
    outs: Vec<(usize, usize)>,
}

fn push_inst(out: &mut Vec<Inst>, inst: Inst) -> Option<usize> {
    if out.len() >= MAX_PATTERN_STATES {
        return None;
    }
    let idx = out.len();
    out.push(inst);
    Some(idx)
}

fn patch_insts(out: &mut [Inst], outs: &[(usize, usize)], target: usize) {
    for &(pc, slot) in outs {
        match &mut out[pc] {
            Inst::Char(_, n)
            | Inst::Any(n)
            | Inst::Class { next: n, .. }
            | Inst::AssertStart(n)
            | Inst::AssertEnd(n)
            | Inst::AssertWord { next: n, .. }
            | Inst::Jump(n) => *n = target,
            Inst::Split(a, b) => {
                if slot == 0 {
                    *a = target;
                } else {
                    *b = target;
                }
            }
            Inst::Match => {}
        }
    }
}

fn concat_frags(out: &mut [Inst], a: Option<Frag>, b: Frag) -> Frag {
    match a {
        None => b,
        Some(a) => {
            patch_insts(out, &a.outs, b.start);
            Frag {
                start: a.start,
                outs: b.outs,
            }
        }
    }
}

fn compile_re(re: &Re, out: &mut Vec<Inst>) -> Option<Frag> {
    match re {
        Re::Empty => {
            let pc = push_inst(out, Inst::Jump(usize::MAX))?;
            Some(Frag {
                start: pc,
                outs: vec![(pc, 0)],
            })
        }
        Re::Char(c) => {
            let pc = push_inst(out, Inst::Char(*c, usize::MAX))?;
            Some(Frag {
                start: pc,
                outs: vec![(pc, 0)],
            })
        }
        Re::Any => {
            let pc = push_inst(out, Inst::Any(usize::MAX))?;
            Some(Frag {
                start: pc,
                outs: vec![(pc, 0)],
            })
        }
        Re::Class { neg, ranges } => {
            let pc = push_inst(
                out,
                Inst::Class {
                    neg: *neg,
                    ranges: ranges.clone(),
                    next: usize::MAX,
                },
            )?;
            Some(Frag {
                start: pc,
                outs: vec![(pc, 0)],
            })
        }
        Re::AssertStart => {
            let pc = push_inst(out, Inst::AssertStart(usize::MAX))?;
            Some(Frag {
                start: pc,
                outs: vec![(pc, 0)],
            })
        }
        Re::AssertEnd => {
            let pc = push_inst(out, Inst::AssertEnd(usize::MAX))?;
            Some(Frag {
                start: pc,
                outs: vec![(pc, 0)],
            })
        }
        Re::AssertWord(positive) => {
            let pc = push_inst(
                out,
                Inst::AssertWord {
                    positive: *positive,
                    next: usize::MAX,
                },
            )?;
            Some(Frag {
                start: pc,
                outs: vec![(pc, 0)],
            })
        }
        Re::Seq(items) => {
            let mut frag: Option<Frag> = None;
            for item in items {
                let f = compile_re(item, out)?;
                frag = Some(concat_frags(out, frag, f));
            }
            Some(match frag {
                Some(f) => f,
                None => {
                    let pc = push_inst(out, Inst::Jump(usize::MAX))?;
                    Frag {
                        start: pc,
                        outs: vec![(pc, 0)],
                    }
                }
            })
        }
        Re::Alt(alts) => {
            let mut iter = alts.iter();
            let first = compile_re(iter.next()?, out)?;
            let mut frag = first;
            for alt in iter {
                let f = compile_re(alt, out)?;
                let split = push_inst(out, Inst::Split(frag.start, f.start))?;
                let mut outs = frag.outs;
                outs.extend(f.outs);
                frag = Frag { start: split, outs };
            }
            Some(frag)
        }
        Re::Repeat(inner, min, max) => {
            let mut frag: Option<Frag> = None;
            for _ in 0..*min {
                let f = compile_re(inner, out)?;
                frag = Some(concat_frags(out, frag, f));
            }
            match max {
                Some(maxn) => {
                    for _ in *min..*maxn {
                        let f = compile_re(inner, out)?;
                        let split = push_inst(out, Inst::Split(f.start, usize::MAX))?;
                        let mut outs = f.outs;
                        outs.push((split, 1));
                        let opt = Frag { start: split, outs };
                        frag = Some(concat_frags(out, frag, opt));
                    }
                }
                None => {
                    let f = compile_re(inner, out)?;
                    let split = push_inst(out, Inst::Split(f.start, usize::MAX))?;
                    patch_insts(out, &f.outs, split);
                    let star = Frag {
                        start: split,
                        outs: vec![(split, 1)],
                    };
                    frag = Some(concat_frags(out, frag, star));
                }
            }
            Some(match frag {
                Some(f) => f,
                None => {
                    let pc = push_inst(out, Inst::Jump(usize::MAX))?;
                    Frag {
                        start: pc,
                        outs: vec![(pc, 0)],
                    }
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_pattern_subset_and_malformed_patterns() {
        assert_eq!(safe_pattern_match("[a-z]+@[a-z]+\\.com", "bob@example.com"), Some(true));
        assert_eq!(safe_pattern_match("[a-z]+@[a-z]+\\.com", "bob@example.org"), Some(false));
        assert_eq!(safe_pattern_match("^\\d{3}-\\d{2}$", "123-45"), Some(true));
        assert_eq!(safe_pattern_match("^(?:ab|cd)*$", "abcdab"), Some(true));
        assert_eq!(safe_pattern_match("(a+)+$", &"a".repeat(2000)), Some(true));
        assert_eq!(safe_pattern_match("(a+)+$", &format!("{}b", "a".repeat(2000))), Some(false));
        assert_eq!(safe_pattern_match("(", "x"), None);
        assert_eq!(safe_pattern_match("[z-a]", "x"), None);
        assert_eq!(safe_pattern_match("(?=x)", "x"), None);
    }
}
