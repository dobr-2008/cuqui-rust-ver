//! Quick-search ranking for the command palette.
//!
//! The palette is a pure data model: items are websites, history entries,
//! open tabs and browser actions, and results are ranked by a fuzzy score.
//! The UI layer (tab bar / palette window) consumes [`QuickSearch::results`].

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PaletteItemKind {
    Action,
    Tab,
    History,
    Website,
}

impl PaletteItemKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Action => "Action",
            Self::Tab => "Tab",
            Self::History => "History",
            Self::Website => "Website",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteAction {
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Reload,
    Back,
    Forward,
    OpenStartPage,
    SwitchSpace(u8),
    ToggleTheme,
}

impl PaletteAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::NewTab => "New tab",
            Self::CloseTab => "Close tab",
            Self::NextTab => "Next tab",
            Self::PreviousTab => "Previous tab",
            Self::Reload => "Reload page",
            Self::Back => "Go back",
            Self::Forward => "Go forward",
            Self::OpenStartPage => "Open start page",
            Self::SwitchSpace(index) => {
                ["Switch to Personal", "Switch to Studio", "Switch to Roam"]
                    .get(index as usize)
                    .copied()
                    .unwrap_or("Switch Space")
            }
            Self::ToggleTheme => "Toggle theme",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteTarget {
    Url(String),
    Action(PaletteAction),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteItem {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub kind: PaletteItemKind,
    pub target: PaletteTarget,
}

#[derive(Clone, Debug, Default)]
pub struct QuickSearch {
    items: Vec<PaletteItem>,
    next_id: u64,
}

impl QuickSearch {
    pub fn new() -> Self {
        Self::default()
    }

    /// A palette preloaded with the default browser actions.
    pub fn with_default_actions() -> Self {
        let mut search = Self::new();
        for action in [
            PaletteAction::NewTab,
            PaletteAction::CloseTab,
            PaletteAction::NextTab,
            PaletteAction::PreviousTab,
            PaletteAction::Reload,
            PaletteAction::Back,
            PaletteAction::Forward,
            PaletteAction::OpenStartPage,
            PaletteAction::SwitchSpace(0),
            PaletteAction::SwitchSpace(1),
            PaletteAction::SwitchSpace(2),
            PaletteAction::ToggleTheme,
        ] {
            search.add(
                PaletteItemKind::Action,
                action.label(),
                "Browser action",
                PaletteTarget::Action(action),
            );
        }
        search
    }

    pub fn add(
        &mut self,
        kind: PaletteItemKind,
        title: impl Into<String>,
        detail: impl Into<String>,
        target: PaletteTarget,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.items.push(PaletteItem {
            id,
            title: title.into(),
            detail: detail.into(),
            kind,
            target,
        });
        id
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        self.items.len() != before
    }

    pub fn clear_kind(&mut self, kind: PaletteItemKind) {
        self.items.retain(|item| item.kind != kind);
    }

    pub fn items(&self) -> &[PaletteItem] {
        &self.items
    }

    pub fn item(&self, id: u64) -> Option<&PaletteItem> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Ranked results for `query`. An empty query returns the items in
    /// insertion order (actions first), capped at `limit`.
    pub fn results(&self, query: &str, limit: usize) -> Vec<&PaletteItem> {
        let query = query.trim();
        if query.is_empty() {
            return self.items.iter().take(limit).collect();
        }

        let mut scored: Vec<(u32, &PaletteItem)> = self
            .items
            .iter()
            .filter_map(|item| {
                let by_title = score(query, &item.title);
                let by_detail = score(query, &item.detail).map(|score| score / 2);
                by_title
                    .into_iter()
                    .chain(by_detail)
                    .max()
                    .map(|score| (score, item))
            })
            .collect();

        scored.sort_by(|left, right| {
            right
                .0
                .cmp(&left.0)
                .then_with(|| left.1.kind.cmp(&right.1.kind))
                .then_with(|| left.1.id.cmp(&right.1.id))
        });
        scored
            .into_iter()
            .take(limit)
            .map(|(_, item)| item)
            .collect()
    }
}

/// Fuzzy score of `query` against `candidate`; `None` when it doesn't match.
///
/// Ranking: exact match > prefix > word-boundary prefix > substring >
/// subsequence. Longer matches and earlier positions score higher.
pub fn score(query: &str, candidate: &str) -> Option<u32> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    let candidate = candidate.to_lowercase();

    if query == candidate {
        return Some(1_000);
    }
    if candidate.starts_with(&query) {
        return Some(900 - (candidate.len() as u32 - query.len() as u32).min(99));
    }
    if let Some(position) = candidate.find(&query) {
        let at_word_boundary = position > 0
            && candidate[..position]
                .chars()
                .last()
                .is_some_and(|character| !character.is_alphanumeric());
        let base = if at_word_boundary { 800 } else { 700 };
        return Some(base - (position as u32).min(99));
    }

    subsequence_score(&query, &candidate)
}

fn subsequence_score(query: &str, candidate: &str) -> Option<u32> {
    let mut query_chars = query.chars().peekable();
    let mut matched = 0u32;
    let mut gaps = 0u32;
    let mut last_match: Option<usize> = None;

    for (index, character) in candidate.chars().enumerate() {
        let Some(expected) = query_chars.peek() else {
            break;
        };
        if character == *expected {
            query_chars.next();
            matched += 1;
            if let Some(last) = last_match {
                gaps += (index - last - 1) as u32;
            }
            last_match = Some(index);
        }
    }

    if query_chars.peek().is_some() {
        return None;
    }
    Some((matched * 100).saturating_sub(gaps.min(90)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_exact_prefix_and_fuzzy_matches() {
        assert!(score("github", "GitHub") > score("hub", "GitHub"));
        assert!(score("hub", "GitHub").unwrap() > 0);
        assert!(score("ghb", "GitHub").is_some());
        assert!(score("zzz", "GitHub").is_none());
    }

    #[test]
    fn results_rank_titles_and_cap_to_limit() {
        let mut search = QuickSearch::with_default_actions();
        search.add(
            PaletteItemKind::Website,
            "GitHub",
            "https://github.com",
            PaletteTarget::Url("https://github.com".into()),
        );
        search.add(
            PaletteItemKind::History,
            "Rust Programming Language",
            "https://rust-lang.org",
            PaletteTarget::Url("https://rust-lang.org".into()),
        );

        let results = search.results("git", 5);
        assert_eq!(results[0].title, "GitHub");
        assert_eq!(search.results("", 3).len(), 3);
        assert!(
            search
                .results("rust", 5)
                .iter()
                .any(|item| item.title.contains("Rust"))
        );
    }

    #[test]
    fn actions_can_be_toggled_and_removed() {
        let mut search = QuickSearch::with_default_actions();
        let count = search.items().len();
        search.clear_kind(PaletteItemKind::Action);
        assert_eq!(search.items().len(), 0);
        assert!(count > 0);

        let id = search.add(
            PaletteItemKind::Tab,
            "Start Page",
            "cuqui://start",
            PaletteTarget::Url("cuqui://start".into()),
        );
        assert!(search.remove(id));
        assert!(!search.remove(id));
    }

    #[test]
    fn action_labels_cover_spaces() {
        assert_eq!(PaletteAction::SwitchSpace(1).label(), "Switch to Studio");
        assert_eq!(PaletteAction::SwitchSpace(9).label(), "Switch Space");
    }
}
