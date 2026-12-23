//! Spaces and tabs: cuqui groups tabs into three Spaces (Personal, Studio,
//! Roam) and remembers where you left off in each one.
//!
//! The shell currently renders a single WebView, so a "tab" is a remembered
//! session (URL + title) that is loaded when activated. The model is ready for
//! a future tab bar or multiple WebViews.

/// Idle time after which background, unpinned tabs may be put to sleep.
#[allow(dead_code)] // Used by the tests and the upcoming chrome layer.
pub const DEFAULT_IDLE_SLEEP_MS: u64 = 5 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpaceId {
    Personal,
    Studio,
    Roam,
}

impl SpaceId {
    pub const ALL: [Self; 3] = [Self::Personal, Self::Studio, Self::Roam];

    #[allow(dead_code)] // Used by the upcoming chrome layer.
    pub fn label(self) -> &'static str {
        match self {
            Self::Personal => "Personal",
            Self::Studio => "Studio",
            Self::Roam => "Roam",
        }
    }

    #[allow(dead_code)] // Used by the upcoming chrome layer.
    pub fn id_str(self) -> &'static str {
        match self {
            Self::Personal => "personal",
            Self::Studio => "studio",
            Self::Roam => "roam",
        }
    }

    #[allow(dead_code)] // Used by the upcoming chrome layer.
    pub fn from_id_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "personal" => Some(Self::Personal),
            "studio" => Some(Self::Studio),
            "roam" => Some(Self::Roam),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Personal => 0,
            Self::Studio => 1,
            Self::Roam => 2,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: u64,
    pub space: SpaceId,
    pub title: String,
    pub url: String,
    pub pinned: bool,
    pub last_active_ms: u64,
    pub sleeping: bool,
}

#[derive(Clone, Debug)]
pub struct SpaceManager {
    active_space: SpaceId,
    active_tab_id: u64,
    next_tab_id: u64,
    last_active_by_space: [Option<u64>; 3],
    tabs: Vec<Tab>,
    start_url: String,
}

impl SpaceManager {
    /// Creates a manager with a single Start Page tab in the Personal Space.
    pub fn new(start_url: impl Into<String>, now_ms: u64) -> Self {
        let start_url = start_url.into();
        Self {
            active_space: SpaceId::Personal,
            active_tab_id: 1,
            next_tab_id: 2,
            last_active_by_space: [Some(1), None, None],
            tabs: vec![Tab {
                id: 1,
                space: SpaceId::Personal,
                title: "Start Page".to_string(),
                url: start_url.clone(),
                pinned: false,
                last_active_ms: now_ms,
                sleeping: false,
            }],
            start_url,
        }
    }

    #[allow(dead_code)] // Used by the upcoming chrome layer.
    pub fn active_space(&self) -> SpaceId {
        self.active_space
    }

    pub fn active_tab_id(&self) -> u64 {
        self.active_tab_id
    }

    #[allow(dead_code)] // Used by the tests and the upcoming chrome layer.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tab(&self, tab_id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == tab_id)
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tab(self.active_tab_id)
    }

    pub fn tabs_in_space(&self, space: SpaceId) -> impl Iterator<Item = &Tab> {
        self.tabs.iter().filter(move |tab| tab.space == space)
    }

    /// Switches to `space`, restoring its last active tab (or its first tab).
    /// Returns the new active tab id, or `None` if the Space is empty.
    pub fn switch_space(&mut self, space: SpaceId, now_ms: u64) -> Option<u64> {
        self.active_space = space;
        let preferred = self.last_active_by_space[space.index()];
        let target = preferred
            .filter(|id| {
                self.tabs
                    .iter()
                    .any(|tab| tab.id == *id && tab.space == space)
            })
            .or_else(|| self.tabs_in_space(space).next().map(|tab| tab.id));

        if let Some(tab_id) = target {
            self.activate_tab(tab_id, now_ms);
        }
        target
    }

    /// Opens a tab in the active Space and makes it active.
    pub fn open_tab(
        &mut self,
        title: impl Into<String>,
        url: impl Into<String>,
        now_ms: u64,
    ) -> u64 {
        let space = self.active_space;
        let id = self.open_tab_in_space(space, title, url, now_ms);
        self.active_tab_id = id;
        self.last_active_by_space[space.index()] = Some(id);
        id
    }

    fn open_tab_in_space(
        &mut self,
        space: SpaceId,
        title: impl Into<String>,
        url: impl Into<String>,
        now_ms: u64,
    ) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(Tab {
            id,
            space,
            title: title.into(),
            url: url.into(),
            pinned: false,
            last_active_ms: now_ms,
            sleeping: false,
        });
        id
    }

    /// Focuses `tab_id`, waking it and switching to its Space.
    pub fn activate_tab(&mut self, tab_id: u64, now_ms: u64) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == tab_id) else {
            return false;
        };
        tab.sleeping = false;
        tab.last_active_ms = now_ms;
        let space = tab.space;
        self.active_space = space;
        self.active_tab_id = tab_id;
        self.last_active_by_space[space.index()] = Some(tab_id);
        true
    }

    /// Closes `tab_id` and returns the active tab id afterwards, seeding a
    /// Start Page if the Space becomes empty.
    pub fn close_tab(&mut self, tab_id: u64, now_ms: u64) -> u64 {
        let Some(position) = self.tabs.iter().position(|tab| tab.id == tab_id) else {
            return self.active_tab_id;
        };

        let removed = self.tabs.remove(position);
        let space = removed.space;
        let was_active = self.active_tab_id == tab_id;
        if self.last_active_by_space[space.index()] == Some(tab_id) {
            self.last_active_by_space[space.index()] = None;
        }

        let remaining: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| (tab.space == space).then_some(index))
            .collect();

        if remaining.is_empty() {
            let id = self.open_tab_in_space(space, "Start Page", self.start_url.clone(), now_ms);
            self.last_active_by_space[space.index()] = Some(id);
            if was_active || self.active_space == space {
                self.active_space = space;
                self.active_tab_id = id;
            }
            return self.active_tab_id;
        }

        if was_active || self.last_active_by_space[space.index()].is_none() {
            let next_index = remaining
                .iter()
                .copied()
                .find(|index| *index >= position)
                .unwrap_or_else(|| *remaining.last().expect("non-empty"));
            let next_id = self.tabs[next_index].id;
            self.last_active_by_space[space.index()] = Some(next_id);
            if was_active {
                self.activate_tab(next_id, now_ms);
            }
        }

        self.active_tab_id
    }

    /// Updates the title and/or URL of `tab_id`.
    pub fn update_tab(
        &mut self,
        tab_id: u64,
        title: Option<&str>,
        url: Option<&str>,
        now_ms: u64,
    ) -> bool {
        let is_active = self.active_tab_id == tab_id;
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == tab_id) else {
            return false;
        };
        if let Some(title) = title {
            tab.title = title.to_string();
        }
        if let Some(url) = url {
            tab.url = url.to_string();
        }
        if is_active {
            tab.last_active_ms = now_ms;
        }
        true
    }

    /// Toggles the pinned flag of `tab_id`; pinned tabs never sleep.
    #[allow(dead_code)] // Used by the upcoming chrome layer.
    pub fn toggle_pin_tab(&mut self, tab_id: u64) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == tab_id) else {
            return false;
        };
        tab.pinned = !tab.pinned;
        if tab.pinned {
            tab.sleeping = false;
        }
        tab.pinned
    }

    /// Moves to the next/previous tab in the active Space.
    pub fn cycle_tab(&mut self, forward: bool, now_ms: u64) -> Option<u64> {
        let ids: Vec<u64> = self
            .tabs_in_space(self.active_space)
            .map(|tab| tab.id)
            .collect();
        if ids.is_empty() {
            return None;
        }
        let current = ids
            .iter()
            .position(|id| *id == self.active_tab_id)
            .unwrap_or(0);
        let next = if forward {
            (current + 1) % ids.len()
        } else {
            (current + ids.len() - 1) % ids.len()
        };
        let id = ids[next];
        self.activate_tab(id, now_ms);
        Some(id)
    }

    /// Puts inactive, unpinned tabs idle for `threshold_ms` to sleep and
    /// returns their ids. A threshold of 0 disables sleeping.
    #[allow(dead_code)] // Used by the upcoming chrome layer.
    pub fn sleep_idle_tabs(&mut self, now_ms: u64, threshold_ms: u64) -> Vec<u64> {
        if threshold_ms == 0 {
            return Vec::new();
        }
        let active = self.active_tab_id;
        let mut slept = Vec::new();
        for tab in &mut self.tabs {
            if tab.id == active || tab.pinned || tab.sleeping {
                continue;
            }
            if now_ms.saturating_sub(tab.last_active_ms) >= threshold_ms {
                tab.sleeping = true;
                slept.push(tab.id);
            }
        }
        slept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_remember_their_last_tab() {
        let mut manager = SpaceManager::new("cuqui://start", 1_000);
        manager.switch_space(SpaceId::Studio, 2_000);
        let studio_tab = manager.open_tab("Paper Studio", "https://paper.design", 3_000);
        assert_eq!(manager.active_tab_id(), studio_tab);

        manager.switch_space(SpaceId::Personal, 4_000);
        assert_eq!(manager.active_tab_id(), 1);

        manager.switch_space(SpaceId::Studio, 5_000);
        assert_eq!(manager.active_tab_id(), studio_tab);
    }

    #[test]
    fn closing_last_tab_seeds_start_page() {
        let mut manager = SpaceManager::new("cuqui://start", 1_000);
        let next = manager.close_tab(1, 2_000);
        let seeded = manager.tab(next).expect("seeded tab");
        assert_eq!(seeded.url, "cuqui://start");
        assert_eq!(manager.tabs().len(), 1);
    }

    #[test]
    fn idle_tabs_sleep_but_active_and_pinned_stay_awake() {
        let mut manager = SpaceManager::new("cuqui://start", 1_000);
        let second = manager.open_tab("Second", "https://example.org", 1_000);
        manager.toggle_pin_tab(second);
        let third = manager.open_tab("Third", "https://example.com", 1_000);
        manager.activate_tab(1, 1_000);

        let slept = manager.sleep_idle_tabs(1_000 + DEFAULT_IDLE_SLEEP_MS, DEFAULT_IDLE_SLEEP_MS);
        assert!(!slept.contains(&1));
        assert!(!slept.contains(&second));
        assert!(slept.contains(&third));
        assert!(manager.sleep_idle_tabs(u64::MAX, 0).is_empty());
    }

    #[test]
    fn cycle_tab_wraps_within_space() {
        let mut manager = SpaceManager::new("cuqui://start", 1_000);
        let second = manager.open_tab("Second", "https://example.org", 1_000);
        assert_eq!(manager.cycle_tab(true, 2_000), Some(1));
        assert_eq!(manager.cycle_tab(false, 3_000), Some(second));
    }
}
