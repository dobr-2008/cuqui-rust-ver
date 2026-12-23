//! The bundled cuqui start page, served as a self-contained `data:` URL.

use url::Url;

use crate::bangs;

const START_PAGE_HTML: &str = include_str!("../assets/start.html");

/// Builds the start page with the bang catalogue injected and returns it as a
/// `data:` URL that can be loaded directly by the WebView.
pub fn start_page_url() -> Url {
    let html = START_PAGE_HTML
        .replace("/*__BANGS__*/", &bangs::bangs_js())
        .replace("__DEFAULT_BANG__", bangs::DEFAULT_BANG);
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

    #[test]
    fn start_page_is_a_data_url_with_bangs() {
        let url = start_page_url();
        assert_eq!(url.scheme(), "data");
        let text = url.as_str();
        assert!(text.contains("%22g%22%3A%20%5B%22Google%22"));
    }
}
