//! Build-time message validation. Formatting itself belongs to rust-i18n.
use std::collections::{BTreeMap, BTreeSet};

pub fn parameters(template: &str) -> Result<BTreeSet<usize>, String> {
    let mut parameters = BTreeSet::new();
    let mut remaining = template;
    while let Some((_, tail)) = remaining.split_once("%{") {
        let (name, tail) = tail
            .split_once('}')
            .ok_or_else(|| "unterminated message argument".to_owned())?;
        let index = name
            .strip_prefix("arg")
            .and_then(|index| index.parse::<usize>().ok())
            .filter(|index| name == format!("arg{index}"))
            .ok_or_else(|| format!("invalid message argument: {name}"))?;
        parameters.insert(index);
        remaining = tail;
    }
    Ok(parameters)
}

pub fn messages(json: &str) -> Result<BTreeMap<String, String>, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let object = value
        .as_object()
        .ok_or("message resource must be an object")?;
    if value["_version"] != 1 {
        return Err("unsupported message resource version".into());
    }
    object
        .iter()
        .filter(|(key, _)| key.as_str() != "_version")
        .map(|(key, value)| {
            if !key.starts_with("ui.")
                || key.len() <= 3
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._".contains(&c))
            {
                return Err(format!("invalid stable message ID: {key}"));
            }
            let text = value
                .as_str()
                .filter(|text| !text.is_empty())
                .ok_or_else(|| format!("empty or non-string message: {key}"))?;
            parameters(text).map_err(|error| format!("{key}: {error}"))?;
            Ok((key.clone(), text.to_owned()))
        })
        .collect()
}

pub fn validate(chinese: &str, english: &str) -> Result<(), String> {
    let chinese = messages(chinese)?;
    let english = messages(english)?;
    if chinese.keys().ne(english.keys()) {
        return Err(format!(
            "locale message IDs differ; missing English: {:?}; missing Chinese: {:?}",
            chinese
                .keys()
                .filter(|key| !english.contains_key(*key))
                .collect::<Vec<_>>(),
            english
                .keys()
                .filter(|key| !chinese.contains_key(*key))
                .collect::<Vec<_>>()
        ));
    }
    for (id, source) in &chinese {
        if parameters(source)? != parameters(&english[id])? {
            return Err(format!("message arguments differ: {id}"));
        }
    }
    Ok(())
}
