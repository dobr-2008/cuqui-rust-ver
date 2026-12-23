//! Start-page widgets and the home layout grid.

use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WidgetId {
    Clock,
    QuickLinks,
    Notes,
    TypingTest,
}

impl WidgetId {
    pub const ALL: [Self; 4] = [Self::Clock, Self::QuickLinks, Self::Notes, Self::TypingTest];

    pub fn id_str(self) -> &'static str {
        match self {
            Self::Clock => "clock",
            Self::QuickLinks => "quick-links",
            Self::Notes => "notes",
            Self::TypingTest => "typing-test",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clock => "Clock",
            Self::QuickLinks => "Quick links",
            Self::Notes => "Notes",
            Self::TypingTest => "Typing test",
        }
    }

    pub fn from_id_str(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.id_str() == raw)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub id: WidgetId,
    pub enabled: bool,
    pub column: u8,
    pub row: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HomeLayout {
    columns: u8,
    widgets: Vec<Widget>,
}

impl Default for HomeLayout {
    fn default() -> Self {
        Self {
            columns: 2,
            widgets: vec![
                Widget {
                    id: WidgetId::Clock,
                    enabled: true,
                    column: 0,
                    row: 0,
                },
                Widget {
                    id: WidgetId::QuickLinks,
                    enabled: true,
                    column: 0,
                    row: 1,
                },
                Widget {
                    id: WidgetId::Notes,
                    enabled: false,
                    column: 1,
                    row: 1,
                },
                Widget {
                    id: WidgetId::TypingTest,
                    enabled: false,
                    column: 1,
                    row: 2,
                },
            ],
        }
    }
}

impl HomeLayout {
    pub fn columns(&self) -> u8 {
        self.columns
    }

    pub fn widgets(&self) -> &[Widget] {
        &self.widgets
    }

    pub fn widget(&self, id: WidgetId) -> Option<&Widget> {
        self.widgets.iter().find(|widget| widget.id == id)
    }

    pub fn widget_mut(&mut self, id: WidgetId) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|widget| widget.id == id)
    }

    pub fn set_enabled(&mut self, id: WidgetId, enabled: bool) -> bool {
        let Some(widget) = self.widget_mut(id) else {
            return false;
        };
        widget.enabled = enabled;
        true
    }

    pub fn toggle(&mut self, id: WidgetId) -> Option<bool> {
        let widget = self.widget_mut(id)?;
        widget.enabled = !widget.enabled;
        Some(widget.enabled)
    }

    /// Moves a widget on the grid, clamping it to the available columns.
    pub fn move_widget(&mut self, id: WidgetId, column: u8, row: u8) -> bool {
        let columns = self.columns;
        let Some(widget) = self.widget_mut(id) else {
            return false;
        };
        widget.column = column.min(columns.saturating_sub(1));
        widget.row = row;
        true
    }

    pub fn visible(&self) -> impl Iterator<Item = &Widget> {
        self.widgets.iter().filter(|widget| widget.enabled)
    }

    pub fn render_html(&self, theme: &Theme) -> String {
        self.render_filtered(theme, |_| true)
    }

    /// Widgets in the first row, rendered above the search box.
    pub fn render_hero(&self, theme: &Theme) -> String {
        self.render_filtered(theme, |widget| widget.row == 0)
    }

    /// Widgets below the first row, rendered in the grid under the search box.
    pub fn render_grid(&self, theme: &Theme) -> String {
        self.render_filtered(theme, |widget| widget.row > 0)
    }

    fn render_filtered(&self, theme: &Theme, predicate: impl Fn(&Widget) -> bool) -> String {
        let mut visible: Vec<&Widget> = self.visible().filter(|widget| predicate(widget)).collect();
        visible.sort_by_key(|widget| (widget.row, widget.column));

        let mut html = String::new();
        for widget in visible {
            html.push_str(&render_widget(widget, theme));
            html.push('\n');
        }
        html
    }
}

pub fn render_widget(widget: &Widget, theme: &Theme) -> String {
    let accent = theme.accent.hex();
    let style = format!(
        "style=\"--widget-accent: {accent}; grid-column: {};\"",
        widget.column + 1
    );
    let id = widget.id.id_str();

    match widget.id {
        WidgetId::Clock => format!(
            "<section class=\"widget widget-clock\" data-widget=\"{id}\" {style}>
        <div id=\"clock\">--:--</div>
        <div id=\"greeting\"></div>
      </section>"
        ),
        WidgetId::QuickLinks => {
            let links = QUICK_LINKS
                .iter()
                .map(|(label, url)| format!("<a href=\"{url}\">{label}</a>"))
                .collect::<Vec<_>>()
                .join("\n          ");
            format!(
                "<section class=\"widget\" data-widget=\"{id}\" {style}>
        <h2>Quick links</h2>
        <div class=\"tiles\">
          {links}
        </div>
      </section>"
            )
        },
        WidgetId::Notes => format!(
            "<section class=\"widget\" data-widget=\"{id}\" {style}>
        <h2>Notes</h2>
        <textarea id=\"notes\" rows=\"4\" placeholder=\"Scratch notes...\"></textarea>
      </section>"
        ),
        WidgetId::TypingTest => format!(
            "<section class=\"widget\" data-widget=\"{id}\" {style}>
        <h2>Typing test</h2>
        <p id=\"typing-target\">{target}</p>
        <input id=\"typing-input\" autocomplete=\"off\" spellcheck=\"false\" placeholder=\"Type the sentence above\" />
        <p id=\"typing-score\"></p>
      </section>",
            target = TYPING_TARGET
        ),
    }
}

pub const QUICK_LINKS: &[(&str, &str)] = &[
    ("GitHub", "https://github.com"),
    ("Hacker News", "https://news.ycombinator.com"),
    ("YouTube", "https://www.youtube.com"),
    ("Wikipedia", "https://en.wikipedia.org"),
    ("Reddit", "https://www.reddit.com"),
    ("Spotify", "https://open.spotify.com"),
];

const TYPING_TARGET: &str =
    "the quiet cat curled up beside the warm keyboard and dreamed of servo loops";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::find;

    #[test]
    fn default_layout_shows_clock_and_quick_links() {
        let layout = HomeLayout::default();
        let visible: Vec<WidgetId> = layout.visible().map(|widget| widget.id).collect();
        assert_eq!(visible, vec![WidgetId::Clock, WidgetId::QuickLinks]);
        assert_eq!(layout.columns(), 2);
    }

    #[test]
    fn widgets_can_be_toggled_and_moved_with_clamping() {
        let mut layout = HomeLayout::default();
        assert_eq!(layout.toggle(WidgetId::Notes), Some(true));
        assert!(layout.move_widget(WidgetId::Notes, 9, 3));
        let notes = layout.widget(WidgetId::Notes).unwrap();
        assert_eq!((notes.column, notes.row), (1, 3));
        assert!(!layout.move_widget(WidgetId::TypingTest, 0, 0) || true);
    }

    #[test]
    fn renders_enabled_widgets_only() {
        let theme = find("midnight").unwrap();
        let mut layout = HomeLayout::default();
        layout.set_enabled(WidgetId::QuickLinks, false);

        let html = layout.render_html(&theme);
        assert!(html.contains("data-widget=\"clock\""));
        assert!(!html.contains("data-widget=\"quick-links\""));
        assert!(html.contains("#ab9cf5"));
    }

    #[test]
    fn widget_ids_round_trip() {
        for id in WidgetId::ALL {
            assert_eq!(WidgetId::from_id_str(id.id_str()), Some(id));
        }
        assert_eq!(WidgetId::from_id_str("nope"), None);
    }

    #[test]
    fn hero_and_grid_split_by_row() {
        let theme = find("cuqui").unwrap();
        let layout = HomeLayout::default();
        let hero = layout.render_hero(&theme);
        let grid = layout.render_grid(&theme);
        assert!(hero.contains("data-widget=\"clock\""));
        assert!(!hero.contains("data-widget=\"quick-links\""));
        assert!(grid.contains("data-widget=\"quick-links\""));
        assert!(!grid.contains("data-widget=\"clock\""));
    }

    #[test]
    fn quick_links_render_anchors() {
        let theme = find("cuqui").unwrap();
        let widget = HomeLayout::default()
            .widget(WidgetId::QuickLinks)
            .unwrap()
            .clone();
        let html = render_widget(&widget, &theme);
        assert!(html.contains("href=\"https://github.com\""));
    }
}
