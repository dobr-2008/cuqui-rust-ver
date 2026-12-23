//! cuqui-core: shared Rust models for the cuqui browser shell.
//!
//! Everything here is UI-agnostic and dependency-free so it can be tested
//! quickly without building the Servo engine:
//!
//! - [`theme`]: themes and the Theme Studio draft/export workflow
//! - [`palette`]: quick-search ranking for the command palette
//! - [`sounds`]: keyboard-sound packs and settings
//! - [`effects`]: browser sound effects settings
//! - [`widgets`]: start-page widget layout and HTML rendering
//! - [`onboarding`]: first-run onboarding state machine
//! - [`split_view`]: split-view layout model
//! - [`prefs`]: tiny key/value preferences store
//! - [`json`]: minimal JSON parser/serializer used for theme import/export

pub mod effects;
pub mod json;
pub mod onboarding;
pub mod palette;
pub mod prefs;
pub mod sounds;
pub mod split_view;
pub mod theme;
pub mod widgets;
