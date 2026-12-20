use crate::error::{AppError, AppResult};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

static VAR_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\{\{\s*([a-zA-Z0-9_.-]+)\s*\}\}").expect("valid regex"));

pub fn normalize_email(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() || !trimmed.contains('@') {
        return None;
    }
    Some(trimmed)
}

pub fn normalize_phone(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let has_plus = trimmed.starts_with('+');
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 7 || digits.len() > 15 {
        return None;
    }
    if has_plus {
        Some(format!("+{digits}"))
    } else if digits.starts_with("00") && digits.len() > 9 {
        Some(format!("+{}", &digits[2..]))
    } else {
        Some(format!("+{digits}"))
    }
}

pub fn slugify(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_dash = false;
    for c in name.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn extract_template_variables(texts: &[&str]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for text in texts {
        for caps in VAR_REGEX.captures_iter(text) {
            if let Some(m) = caps.get(1) {
                set.insert(m.as_str().to_string());
            }
        }
    }
    set.into_iter().collect()
}

pub fn render_template_strict(
    template: &str,
    vars: &HashMap<String, String>,
    allow_missing: bool,
) -> AppResult<String> {
    let mut missing = Vec::new();
    let rendered = VAR_REGEX.replace_all(template, |caps: &regex::Captures| {
        let key = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        match vars.get(key) {
            Some(val) => val.clone(),
            None => {
                if !allow_missing {
                    missing.push(key.to_string());
                }
                String::new()
            }
        }
    });

    if !missing.is_empty() {
        missing.sort();
        missing.dedup();
        return Err(AppError::Validation(format!(
            "Missing template variable(s): {}",
            missing.join(", ")
        )));
    }
    Ok(rendered.into_owned())
}

pub fn build_contact_variables(
    full_name: &str,
    email: Option<&str>,
    phone: Option<&str>,
    company: Option<&str>,
    address: Option<&str>,
    custom_fields: &Value,
    overrides: Option<&Value>,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    map.insert("name".into(), full_name.to_string());
    map.insert("full_name".into(), full_name.to_string());
    if let Some(first) = full_name.split_whitespace().next() {
        map.insert("first_name".into(), first.to_string());
    }
    if let Some(e) = email {
        map.insert("email".into(), e.to_string());
    }
    if let Some(p) = phone {
        map.insert("phone".into(), p.to_string());
    }
    if let Some(c) = company {
        map.insert("company".into(), c.to_string());
    }
    if let Some(a) = address {
        map.insert("address".into(), a.to_string());
    }
    if let Some(obj) = custom_fields.as_object() {
        for (k, v) in obj {
            let val_str = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            map.insert(k.clone(), val_str.clone());
            map.insert(format!("custom.{k}"), val_str);
        }
    }
    if let Some(obj) = overrides.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            let val_str = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            map.insert(k.clone(), val_str);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalization() {
        assert_eq!(normalize_email("  Foo.Bar@Example.COM "), Some("foo.bar@example.com".into()));
        assert_eq!(normalize_email("invalid"), None);
        assert_eq!(normalize_phone("+1 (555) 234-5678"), Some("+15552345678".into()));
        assert_eq!(normalize_phone("0044 7911 123456"), Some("+447911123456".into()));
    }

    #[test]
    fn test_template_variables() {
        let vars = extract_template_variables(&["Hi {{name}} from {{ company }}", "Email: {{email}}"]);
        assert_eq!(vars, vec!["company", "email", "name"]);

        let mut map = HashMap::new();
        map.insert("name".into(), "Amina".into());
        assert!(render_template_strict("Hi {{name}}, {{company}}", &map, false).is_err());
        assert_eq!(
            render_template_strict("Hi {{name}}, {{company}}", &map, true).unwrap(),
            "Hi Amina, "
        );
    }
}
