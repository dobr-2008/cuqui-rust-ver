//! The bundled cuqui start page, served as a self-contained `data:` URL.

use cuqui_core::onboarding::Onboarding;
use cuqui_core::theme::Theme;
use cuqui_core::widgets::HomeLayout;
use url::Url;

use crate::bangs;

const START_PAGE_HTML: &str = include_str!("../assets/start.html");

/// What to render into the start page.
pub struct StartPageOptions<'a> {
    /// When set, the theme's colors override the page's system-adaptive CSS.
    pub theme: Option<&'a Theme>,
    /// When set, a first-run welcome card is shown.
    pub onboarding: Option<&'a Onboarding>,
    pub layout: &'a HomeLayout,
}

/// Builds the start page and returns it as a `data:` URL that can be loaded
/// directly by the WebView.
pub fn start_page_url(options: &StartPageOptions<'_>) -> Url {
    let widget_theme = options.theme.cloned().unwrap_or_default();
    let theme_css = options
        .theme
        .map(|theme| format!("/* theme: {} */\n      {}", theme.id, theme.css_variables()))
        .unwrap_or_default();
    let onboarding = options
        .onboarding
        .map(Onboarding::render_html)
        .unwrap_or_default();

    let html = START_PAGE_HTML
        .replace("/*__BANGS__*/", &bangs::bangs_js())
        .replace("__DEFAULT_BANG__", bangs::DEFAULT_BANG)
        .replace("/*__THEME_CSS__*/", &theme_css)
        .replace("<!--__ONBOARDING__-->", &onboarding)
        .replace(
            "<!--__HERO_WIDGETS__-->",
            &options.layout.render_hero(&widget_theme),
        )
        .replace(
            "<!--__WIDGETS__-->",
            &options.layout.render_grid(&widget_theme),
        );

    let encoded = percent_encode(&html);
    Url::parse(&format!("data:text/html;charset=utf-8,{encoded}"))
        .expect("start page data URL is valid")
}

fn percent_encode(input: &str) -> String {
    let mut result = String::with_capacity(input.len() * 3);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(byte as char);
            }
            _ => result.push_str(&format!("%{byte:02X}")),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use cuqui_core::onboarding::Onboarding;

    #[test]
    fn start_page_is_a_data_url_with_bangs_and_widgets() {
        let layout = HomeLayout::default();
        let onboarding = Onboarding::new();
        let url = start_page_url(&StartPageOptions {
            theme: None,
            onboarding: Some(&onboarding),
            layout: &layout,
        });
        assert_eq!(url.scheme(), "data");
        let text = url.as_str();
        // Bang table and widgets made it into the page.
        assert!(text.contains("%22g%22%3A%20%5B%22Google%22"));
        assert!(text.contains("data-widget%3D%22clock%22"));
        assert!(text.contains("Welcome%20to%20cuqui"));
    }

    #[test]
    fn explicit_theme_overrides_page_colors() {
        let layout = HomeLayout::default();
        let theme = cuqui_core::theme::find("midnight").unwrap();
        let url = start_page_url(&StartPageOptions {
            theme: Some(&theme),
            onboarding: None,
            layout: &layout,
        });
        let text = url.as_str();
        assert!(text.contains("theme%3A%20midnight"));
        assert!(text.contains("--bg%3A%20%23131117%3B"));
    }

    #[test]
    fn no_theme_leaves_system_adaptation_untouched() {
        let layout = HomeLayout::default();
        let url = start_page_url(&StartPageOptions {
            theme: None,
            onboarding: None,
            layout: &layout,
        });
        assert!(!url.as_str().contains("theme%3A"));
    }
}
