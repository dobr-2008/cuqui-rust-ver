//! A tiny key/value preferences store (`key=value` lines).

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    entries: BTreeMap<String, String>,
}

impl Prefs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses `key=value` lines; `#` starts a comment and blank lines are ignored.
    pub fn parse(input: &str) -> Self {
        let mut entries = BTreeMap::new();
        for line in input.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                if !key.is_empty() {
                    entries.insert(key.to_string(), value.trim().to_string());
                }
            }
        }
        Self { entries }
    }

    pub fn format(&self) -> String {
        let mut output = String::new();
        for (key, value) in &self.entries {
            output.push_str(key);
            output.push('=');
            output.push_str(value);
            output.push('\n');
        }
        output
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            "1" | "true" | "yes" => Some(true),
            "0" | "false" | "no" => Some(false),
            _ => None,
        }
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.entries.insert(key.to_string(), value.into());
    }

    pub fn set_bool(&mut self, key: &str, value: bool) {
        self.set(key, if value { "1" } else { "0" });
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_round_trip() {
        let prefs = Prefs::parse(
            "# cuqui preferences\nonboarding.completed=1\ntheme.id=midnight\n\nempty=\n",
        );
        assert_eq!(prefs.get("onboarding.completed"), Some("1"));
        assert_eq!(prefs.get("theme.id"), Some("midnight"));
        assert_eq!(prefs.get("empty"), Some(""));
        assert_eq!(prefs.get("missing"), None);

        let reparsed = Prefs::parse(&prefs.format());
        assert_eq!(prefs, reparsed);
    }

    #[test]
    fn bools_and_updates() {
        let mut prefs = Prefs::new();
        assert_eq!(prefs.get_bool("flag"), None);
        prefs.set_bool("flag", true);
        assert_eq!(prefs.get_bool("flag"), Some(true));
        prefs.set("flag", "no");
        assert_eq!(prefs.get_bool("flag"), Some(false));
        prefs.set("flag", "maybe");
        assert_eq!(prefs.get_bool("flag"), None);

        assert_eq!(prefs.remove("flag"), Some("maybe".to_string()));
        assert!(prefs.is_empty());
    }

    #[test]
    fn ignores_invalid_lines() {
        let prefs = Prefs::parse("no-equals-sign\n=missing-key\nkey=value\n");
        assert_eq!(prefs.len(), 1);
        assert_eq!(prefs.get("key"), Some("value"));
    }
}
