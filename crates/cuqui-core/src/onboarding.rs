//! First-run onboarding state machine.
//!
//! The native chrome that would host this flow doesn't exist yet, so the
//! start page shows a single welcome card when [`Onboarding::render_html`] is
//! asked for one. The step machine is ready for a real wizard later.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnboardingStep {
    Welcome,
    Search,
    Shortcuts,
    Done,
}

impl OnboardingStep {
    pub const FLOW: [Self; 3] = [Self::Welcome, Self::Search, Self::Shortcuts];

    pub fn title(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome to cuqui",
            Self::Search => "Search, links and bangs",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::Done => "All set",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Search => 1,
            Self::Shortcuts => 2,
            Self::Done => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Onboarding {
    step: OnboardingStep,
}

impl Default for Onboarding {
    fn default() -> Self {
        Self::new()
    }
}

impl Onboarding {
    pub fn new() -> Self {
        Self {
            step: OnboardingStep::Welcome,
        }
    }

    pub fn step(&self) -> OnboardingStep {
        self.step
    }

    pub fn is_finished(&self) -> bool {
        self.step == OnboardingStep::Done
    }

    /// Progress as `(current, total)` over the visible steps, e.g. `(1, 3)`.
    pub fn progress(&self) -> (usize, usize) {
        ((self.step.index() + 1).min(3), 3)
    }

    pub fn next(&mut self) -> OnboardingStep {
        self.step = match self.step {
            OnboardingStep::Welcome => OnboardingStep::Search,
            OnboardingStep::Search => OnboardingStep::Shortcuts,
            OnboardingStep::Shortcuts | OnboardingStep::Done => OnboardingStep::Done,
        };
        self.step
    }

    pub fn back(&mut self) -> OnboardingStep {
        self.step = match self.step {
            OnboardingStep::Welcome => OnboardingStep::Welcome,
            OnboardingStep::Search => OnboardingStep::Welcome,
            OnboardingStep::Shortcuts => OnboardingStep::Search,
            OnboardingStep::Done => OnboardingStep::Shortcuts,
        };
        self.step
    }

    pub fn skip(&mut self) {
        self.step = OnboardingStep::Done;
    }

    /// The welcome card shown on the start page (empty once finished).
    pub fn render_html(&self) -> String {
        if self.is_finished() {
            return String::new();
        }
        let (current, total) = self.progress();
        format!(
            "<aside class=\"onboarding\" role=\"note\">
        <p class=\"onboarding-kicker\">Step {current} of {total} · first run</p>
        <h2>Welcome to cuqui</h2>
        <p>Search or type an address above. Bangs like <code>!yt</code> or
        <code>!gh</code> jump straight to a site, and <kbd>Tab</kbd> completes them.</p>
        <p class=\"onboarding-hint\">Navigate anywhere to finish setup.</p>
      </aside>"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_moves_forward_and_back() {
        let mut onboarding = Onboarding::new();
        assert_eq!(onboarding.progress(), (1, 3));
        assert_eq!(onboarding.next(), OnboardingStep::Search);
        assert_eq!(onboarding.progress(), (2, 3));
        assert_eq!(onboarding.next(), OnboardingStep::Shortcuts);
        assert_eq!(onboarding.next(), OnboardingStep::Done);
        assert!(onboarding.is_finished());

        onboarding.back();
        assert_eq!(onboarding.step(), OnboardingStep::Shortcuts);
    }

    #[test]
    fn skip_finishes_and_stops_rendering() {
        let mut onboarding = Onboarding::new();
        assert!(onboarding.render_html().contains("Welcome to cuqui"));
        onboarding.skip();
        assert!(onboarding.is_finished());
        assert!(onboarding.render_html().is_empty());
    }

    #[test]
    fn progress_is_capped_for_done() {
        let mut onboarding = Onboarding::new();
        onboarding.skip();
        assert_eq!(onboarding.progress(), (3, 3));
    }
}
