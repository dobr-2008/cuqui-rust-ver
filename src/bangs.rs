//! Search "bangs" (`!yt cats`) and smart address-bar input handling.
//!
//! Ported from the idea used by Cuqui's Gecko frontend: a bang is a short tag
//! that redirects a search to a specific site. Cuqui uses the Helium bang
//! catalogue; this shell ships a curated set of the most common entries.

use url::Url;

/// Default search engine used when no bang is given.
pub const DEFAULT_BANG: &str = "g";

/// Placeholder replaced with the (encoded) search terms in a bang template.
const SEARCH_TERMS: &str = "{searchTerms}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bang {
    pub tag: &'static str,
    pub name: &'static str,
    pub template: &'static str,
}

/// Curated subset of the bang catalogue (all templates must be HTTPS).
pub const BANGS: &[Bang] = &[
    Bang {
        tag: "g",
        name: "Google",
        template: "https://www.google.com/search?q={searchTerms}",
    },
    Bang {
        tag: "ddg",
        name: "DuckDuckGo",
        template: "https://duckduckgo.com/?q={searchTerms}",
    },
    Bang {
        tag: "b",
        name: "Bing",
        template: "https://www.bing.com/search?q={searchTerms}",
    },
    Bang {
        tag: "w",
        name: "Wikipedia",
        template: "https://en.wikipedia.org/w/index.php?search={searchTerms}",
    },
    Bang {
        tag: "yt",
        name: "YouTube",
        template: "https://www.youtube.com/results?search_query={searchTerms}",
    },
    Bang {
        tag: "gh",
        name: "GitHub",
        template: "https://github.com/search?q={searchTerms}",
    },
    Bang {
        tag: "so",
        name: "Stack Overflow",
        template: "https://stackoverflow.com/search?q={searchTerms}",
    },
    Bang {
        tag: "md",
        name: "MDN",
        template: "https://developer.mozilla.org/en-US/search?q={searchTerms}",
    },
    Bang {
        tag: "crates",
        name: "crates.io",
        template: "https://crates.io/search?q={searchTerms}",
    },
    Bang {
        tag: "docs",
        name: "docs.rs",
        template: "https://docs.rs/releases/search?query={searchTerms}",
    },
    Bang {
        tag: "npm",
        name: "npm",
        template: "https://www.npmjs.com/search?q={searchTerms}",
    },
    Bang {
        tag: "pypi",
        name: "PyPI",
        template: "https://pypi.org/search/?q={searchTerms}",
    },
    Bang {
        tag: "r",
        name: "Reddit",
        template: "https://www.reddit.com/search/?q={searchTerms}",
    },
    Bang {
        tag: "hn",
        name: "Hacker News",
        template: "https://hn.algolia.com/?q={searchTerms}",
    },
    Bang {
        tag: "x",
        name: "X",
        template: "https://x.com/search?q={searchTerms}",
    },
    Bang {
        tag: "a",
        name: "Amazon",
        template: "https://www.amazon.com/s?k={searchTerms}",
    },
    Bang {
        tag: "imdb",
        name: "IMDb",
        template: "https://www.imdb.com/find/?q={searchTerms}",
    },
    Bang {
        tag: "maps",
        name: "Google Maps",
        template: "https://www.google.com/maps/search/{searchTerms}",
    },
    Bang {
        tag: "translate",
        name: "Google Translate",
        template: "https://translate.google.com/?text={searchTerms}",
    },
    Bang {
        tag: "wolfram",
        name: "Wolfram Alpha",
        template: "https://www.wolframalpha.com/input?i={searchTerms}",
    },
    Bang {
        tag: "arxiv",
        name: "arXiv",
        template: "https://arxiv.org/abs/{searchTerms}",
    },
    Bang {
        tag: "scholar",
        name: "Google Scholar",
        template: "https://scholar.google.com/scholar?q={searchTerms}",
    },
    Bang {
        tag: "spotify",
        name: "Spotify",
        template: "https://open.spotify.com/search/{searchTerms}",
    },
    Bang {
        tag: "twitch",
        name: "Twitch",
        template: "https://www.twitch.tv/search?term={searchTerms}",
    },
    Bang {
        tag: "steam",
        name: "Steam",
        template: "https://store.steampowered.com/search/?term={searchTerms}",
    },
    Bang {
        tag: "dict",
        name: "Dictionary",
        template: "https://www.merriam-webster.com/dictionary/{searchTerms}",
    },
    Bang {
        tag: "img",
        name: "Google Images",
        template: "https://www.google.com/search?tbm=isch&q={searchTerms}",
    },
    Bang {
        tag: "news",
        name: "Google News",
        template: "https://news.google.com/search?q={searchTerms}",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BangMatch {
    pub tag: String,
    pub name: &'static str,
    pub terms: String,
    template: &'static str,
}

impl BangMatch {
    /// The final URL for this bang, with the search terms encoded.
    pub fn target(&self) -> Url {
        let search = self
            .template
            .replace(SEARCH_TERMS, &encode_search_terms(&self.terms));
        Url::parse(&search).expect("bang templates are valid HTTPS URLs")
    }
}

pub fn find_bang(tag: &str) -> Option<&'static Bang> {
    BANGS.iter().find(|bang| bang.tag == tag)
}

/// Matches `!tag terms`, resolving `!` alone to the default bang and
/// `!prefix` to the shortest matching tag.
pub fn match_bang(input: &str) -> Option<BangMatch> {
    let input = input.trim_start();
    let rest = input.strip_prefix('!')?;
    let (typed, terms) = match rest.find(char::is_whitespace) {
        Some(index) => (&rest[..index], rest[index..].trim()),
        None => (rest, ""),
    };
    let typed = typed.to_lowercase();

    let tag = if typed.is_empty() {
        DEFAULT_BANG.to_string()
    } else if find_bang(&typed).is_some() {
        typed
    } else {
        BANGS
            .iter()
            .map(|bang| bang.tag)
            .filter(|tag| tag.starts_with(&typed))
            .min_by_key(|tag| tag.len())?
            .to_string()
    };

    let bang = find_bang(&tag)?;
    Some(BangMatch {
        tag,
        name: bang.name,
        terms: terms.to_string(),
        template: bang.template,
    })
}

/// Turns address-bar input into a URL: explicit URLs are kept, bang/search
/// queries are expanded, and bare domains get `https://`.
pub fn resolve_input(input: &str) -> Url {
    let input = input.trim();
    if let Some(bang) = match_bang(input) {
        return bang.target();
    }

    if let Ok(url) = Url::parse(input) {
        if matches!(url.scheme(), "http" | "https" | "file" | "data" | "about") {
            return url;
        }
    }

    if !input.chars().any(char::is_whitespace) && input.contains('.') {
        if let Ok(url) = Url::parse(&format!("https://{input}")) {
            return url;
        }
    }

    let default = find_bang(DEFAULT_BANG).expect("default bang exists");
    Url::parse(
        &default
            .template
            .replace(SEARCH_TERMS, &encode_search_terms(input)),
    )
    .expect("default bang template is a valid URL")
}

/// JavaScript object literal mapping bang tags to `[name, template]` pairs,
/// used by the bundled start page.
pub fn bangs_js() -> String {
    let entries = BANGS
        .iter()
        .map(|bang| {
            format!(
                "{}: [{}, {}]",
                js_string(bang.tag),
                js_string(bang.name),
                js_string(bang.template)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{{{entries}}}")
}

fn js_string(value: &str) -> String {
    let mut result = String::with_capacity(value.len() + 2);
    result.push('"');
    for character in value.chars() {
        match character {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            _ => result.push(character),
        }
    }
    result.push('"');
    result
}

/// `encodeURIComponent`-style encoding for search terms.
pub fn encode_search_terms(terms: &str) -> String {
    let mut result = String::with_capacity(terms.len());
    for byte in terms.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => result.push(byte as char),
            _ => result.push_str(&format!("%{byte:02X}")),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_bangs_by_tag_and_prefix() {
        assert_eq!(match_bang("!yt jazz").unwrap().tag, "yt");
        assert_eq!(match_bang("!y jazz").unwrap().tag, "yt");
        assert!(match_bang("!zzz").is_none());
    }

    #[test]
    fn bare_bang_uses_default_search() {
        let bang = match_bang("!").unwrap();
        assert_eq!(bang.tag, DEFAULT_BANG);
    }

    #[test]
    fn encodes_search_terms() {
        assert_eq!(encode_search_terms("a b&c"), "a%20b%26c");
        let url = match_bang("!w servo browser").unwrap().target();
        assert_eq!(
            url.as_str(),
            "https://en.wikipedia.org/w/index.php?search=servo%20browser"
        );
    }

    #[test]
    fn resolves_urls_searches_and_domains() {
        assert_eq!(
            resolve_input("https://servo.org").as_str(),
            "https://servo.org/"
        );
        assert_eq!(
            resolve_input("example.com").as_str(),
            "https://example.com/"
        );
        assert!(
            resolve_input("rust web engine")
                .as_str()
                .starts_with("https://www.google.com/search?q=rust%20web%20engine")
        );
    }
}
