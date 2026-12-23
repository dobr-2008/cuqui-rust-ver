//! Themes and the Theme Studio workflow.
//!
//! A theme is a small set of colors plus a name. The Studio keeps a draft
//! theme that can be tweaked, reset, applied, and exported/imported as JSON.

use crate::json::Json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.trim().strip_prefix('#')?;
        let parse = |slice: &str| u8::from_str_radix(slice, 16).ok();
        match hex.len() {
            3 => {
                let digits: Vec<u8> = hex
                    .chars()
                    .map(|c| c.to_digit(16).map(|d| d as u8 * 17))
                    .collect::<Option<_>>()?;
                Some(Self::rgb(digits[0], digits[1], digits[2]))
            }
            6 => Some(Self::rgb(
                parse(&hex[0..2])?,
                parse(&hex[2..4])?,
                parse(&hex[4..6])?,
            )),
            _ => None,
        }
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn rgba(self, alpha: f32) -> String {
        format!(
            "rgba({}, {}, {}, {:.2})",
            self.r,
            self.g,
            self.b,
            alpha.clamp(0.0, 1.0)
        )
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::rgb(0x7f, 0x6f, 0xd0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub dark: bool,
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
}

impl Default for Theme {
    fn default() -> Self {
        presets().into_iter().next().expect("at least one preset")
    }
}

impl Theme {
    /// CSS custom properties consumed by the start page.
    pub fn css_variables(&self) -> String {
        [
            format!("--bg: {};", self.background.hex()),
            format!("--fg: {};", self.text.hex()),
            format!("--muted: {};", self.muted.hex()),
            format!(
                "--card: {};",
                self.surface.rgba(if self.dark { 0.06 } else { 0.72 })
            ),
            format!(
                "--border: {};",
                self.text.rgba(if self.dark { 0.10 } else { 0.09 })
            ),
            format!("--accent: {};", self.accent.hex()),
            format!(
                "--accent-glow: {};",
                self.accent.rgba(if self.dark { 0.20 } else { 0.18 })
            ),
            format!(
                "--glow: {};",
                self.accent.rgba(if self.dark { 0.20 } else { 0.16 })
            ),
            format!(
                "--shadow: 0 18px 60px {};",
                if self.dark {
                    Color::rgb(0, 0, 0).rgba(0.45)
                } else {
                    self.text.rgba(0.10)
                }
            ),
        ]
        .join("\n      ")
    }

    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            ("id".into(), self.id.as_str().into()),
            ("name".into(), self.name.as_str().into()),
            ("dark".into(), self.dark.into()),
            ("background".into(), self.background.hex().into()),
            ("surface".into(), self.surface.hex().into()),
            ("text".into(), self.text.hex().into()),
            ("muted".into(), self.muted.hex().into()),
            ("accent".into(), self.accent.hex().into()),
        ])
    }

    pub fn from_json(value: &Json) -> Result<Self, ThemeError> {
        let string = |key: &'static str| -> Result<String, ThemeError> {
            value
                .get(key)
                .and_then(Json::as_str)
                .map(str::to_owned)
                .ok_or(ThemeError::MissingField(key))
        };
        let color = |key: &'static str| -> Result<Color, ThemeError> {
            let text = string(key)?;
            Color::from_hex(&text).ok_or(ThemeError::InvalidColor(key))
        };
        Ok(Self {
            id: string("id")?,
            name: string("name")?,
            dark: value
                .get("dark")
                .and_then(Json::as_bool)
                .ok_or(ThemeError::MissingField("dark"))?,
            background: color("background")?,
            surface: color("surface")?,
            text: color("text")?,
            muted: color("muted")?,
            accent: color("accent")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeError {
    InvalidJson(String),
    MissingField(&'static str),
    InvalidColor(&'static str),
}

impl std::fmt::Display for ThemeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThemeError::InvalidJson(message) => write!(formatter, "invalid theme JSON: {message}"),
            ThemeError::MissingField(field) => write!(formatter, "theme is missing `{field}`"),
            ThemeError::InvalidColor(field) => {
                write!(formatter, "theme has an invalid `{field}` color")
            }
        }
    }
}

impl std::error::Error for ThemeError {}

pub fn presets() -> Vec<Theme> {
    vec![
        Theme {
            id: "cuqui".into(),
            name: "Cuqui".into(),
            dark: false,
            background: Color::rgb(0xf7, 0xf5, 0xf2),
            surface: Color::rgb(0xff, 0xff, 0xff),
            text: Color::rgb(0x2b, 0x28, 0x33),
            muted: Color::rgb(0x83, 0x7d, 0x8d),
            accent: Color::rgb(0x7f, 0x6f, 0xd0),
        },
        Theme {
            id: "midnight".into(),
            name: "Midnight".into(),
            dark: true,
            background: Color::rgb(0x13, 0x11, 0x17),
            surface: Color::rgb(0x1d, 0x1a, 0x24),
            text: Color::rgb(0xec, 0xe9, 0xf2),
            muted: Color::rgb(0x97, 0x91, 0xa4),
            accent: Color::rgb(0xab, 0x9c, 0xf5),
        },
        Theme {
            id: "sakura".into(),
            name: "Sakura".into(),
            dark: false,
            background: Color::rgb(0xfd, 0xf3, 0xf6),
            surface: Color::rgb(0xff, 0xff, 0xff),
            text: Color::rgb(0x3a, 0x2a, 0x32),
            muted: Color::rgb(0x9a, 0x7f, 0x8b),
            accent: Color::rgb(0xd4, 0x6a, 0x9a),
        },
        Theme {
            id: "forest".into(),
            name: "Forest".into(),
            dark: true,
            background: Color::rgb(0x0f, 0x15, 0x12),
            surface: Color::rgb(0x18, 0x21, 0x1c),
            text: Color::rgb(0xe6, 0xef, 0xe8),
            muted: Color::rgb(0x8a, 0x9c, 0x8f),
            accent: Color::rgb(0x6f, 0xc9, 0x8f),
        },
        Theme {
            id: "ocean".into(),
            name: "Ocean".into(),
            dark: true,
            background: Color::rgb(0x0e, 0x14, 0x1b),
            surface: Color::rgb(0x17, 0x20, 0x2a),
            text: Color::rgb(0xe7, 0xef, 0xf5),
            muted: Color::rgb(0x86, 0x99, 0xa8),
            accent: Color::rgb(0x58, 0xb6, 0xe8),
        },
        Theme {
            id: "mono".into(),
            name: "Mono".into(),
            dark: false,
            background: Color::rgb(0xf4, 0xf4, 0xf4),
            surface: Color::rgb(0xff, 0xff, 0xff),
            text: Color::rgb(0x1c, 0x1c, 0x1c),
            muted: Color::rgb(0x77, 0x77, 0x77),
            accent: Color::rgb(0x33, 0x33, 0x33),
        },
    ]
}

pub fn find(id: &str) -> Option<Theme> {
    presets().into_iter().find(|theme| theme.id == id)
}

/// A color slot that the Theme Studio can edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSlot {
    Background,
    Surface,
    Text,
    Muted,
    Accent,
}

impl ColorSlot {
    pub const ALL: [Self; 5] = [
        Self::Background,
        Self::Surface,
        Self::Text,
        Self::Muted,
        Self::Accent,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Background => "Background",
            Self::Surface => "Surface",
            Self::Text => "Text",
            Self::Muted => "Muted text",
            Self::Accent => "Accent",
        }
    }
}

/// The Theme Studio: edit a draft theme, then apply or export it.
#[derive(Clone, Debug)]
pub struct ThemeStudio {
    draft: Theme,
    applied: Theme,
}

impl ThemeStudio {
    pub fn new(base: &Theme) -> Self {
        Self {
            draft: base.clone(),
            applied: base.clone(),
        }
    }

    pub fn draft(&self) -> &Theme {
        &self.draft
    }

    pub fn applied(&self) -> &Theme {
        &self.applied
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.draft.name = name.into();
        self.draft.id = slug(&self.draft.name);
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.draft.dark = dark;
    }

    pub fn color(&self, slot: ColorSlot) -> Color {
        match slot {
            ColorSlot::Background => self.draft.background,
            ColorSlot::Surface => self.draft.surface,
            ColorSlot::Text => self.draft.text,
            ColorSlot::Muted => self.draft.muted,
            ColorSlot::Accent => self.draft.accent,
        }
    }

    pub fn set_color(&mut self, slot: ColorSlot, color: Color) {
        match slot {
            ColorSlot::Background => self.draft.background = color,
            ColorSlot::Surface => self.draft.surface = color,
            ColorSlot::Text => self.draft.text = color,
            ColorSlot::Muted => self.draft.muted = color,
            ColorSlot::Accent => self.draft.accent = color,
        }
    }

    /// Discards draft changes, restoring the applied theme.
    pub fn reset(&mut self) {
        self.draft = self.applied.clone();
    }

    /// Commits the draft and returns a copy of the applied theme.
    pub fn apply(&mut self) -> Theme {
        self.applied = self.draft.clone();
        self.applied.clone()
    }

    pub fn export(&self) -> String {
        self.draft.to_json().stringify()
    }

    pub fn import(&mut self, text: &str) -> Result<(), ThemeError> {
        let value =
            Json::parse(text).map_err(|error| ThemeError::InvalidJson(error.to_string()))?;
        self.draft = Theme::from_json(&value)?;
        Ok(())
    }
}

fn slug(name: &str) -> String {
    let mut id = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            id.extend(character.to_lowercase());
        } else if !id.ends_with('-') {
            id.push('-');
        }
    }
    id.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_parse_and_format() {
        let color = Color::from_hex("#7f6fd0").unwrap();
        assert_eq!(color, Color::rgb(0x7f, 0x6f, 0xd0));
        assert_eq!(color.hex(), "#7f6fd0");
        assert_eq!(Color::from_hex("#fff"), Some(Color::rgb(255, 255, 255)));
        assert_eq!(Color::from_hex("nope"), None);
    }

    #[test]
    fn studio_edits_reset_and_applies() {
        let base = find("midnight").unwrap();
        let mut studio = ThemeStudio::new(&base);
        studio.set_color(ColorSlot::Accent, Color::rgb(255, 0, 0));
        assert_eq!(studio.draft().accent, Color::rgb(255, 0, 0));
        assert_eq!(studio.applied().accent, base.accent);

        let applied = studio.apply();
        assert_eq!(applied.accent, Color::rgb(255, 0, 0));

        studio.set_color(ColorSlot::Accent, Color::rgb(0, 255, 0));
        studio.reset();
        assert_eq!(studio.draft().accent, Color::rgb(255, 0, 0));
    }

    #[test]
    fn export_import_round_trip() {
        let mut studio = ThemeStudio::new(&find("sakura").unwrap());
        studio.set_name("My Theme");
        studio.set_color(ColorSlot::Background, Color::rgb(1, 2, 3));
        let exported = studio.export();

        let mut other = ThemeStudio::new(&find("mono").unwrap());
        other.import(&exported).unwrap();
        assert_eq!(other.draft().name, "My Theme");
        assert_eq!(other.draft().id, "my-theme");
        assert_eq!(other.draft().background, Color::rgb(1, 2, 3));
    }

    #[test]
    fn import_rejects_bad_themes() {
        let mut studio = ThemeStudio::new(&find("cuqui").unwrap());
        assert!(studio.import("not json").is_err());
        assert!(studio.import(r#"{"id": "x"}"#).is_err());
        assert!(
            studio
                .import(
                    r##"{"id":"x","name":"X","dark":false,"background":"zzz","surface":"#fff","text":"#000","muted":"#777","accent":"#123"}"##
                )
                .is_err()
        );
    }

    #[test]
    fn css_variables_include_every_slot() {
        let css = find("cuqui").unwrap().css_variables();
        for variable in ["--bg:", "--fg:", "--muted:", "--card:", "--accent:"] {
            assert!(css.contains(variable), "missing {variable} in {css}");
        }
    }
}
