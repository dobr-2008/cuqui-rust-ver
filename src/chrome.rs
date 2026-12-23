//! Native browser chrome drawn with egui: tab strip, toolbar, command palette
//! and settings. The WebView is rendered into an offscreen context and blitted
//! underneath the chrome by a paint callback.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use cuqui_core::effects::{BrowserEffect, EffectsSettings};
use cuqui_core::palette::{PaletteAction, PaletteItemKind, PaletteTarget, QuickSearch};
use cuqui_core::sounds::{KeyboardSoundSettings, builtin_packs};
use cuqui_core::split_view::{SplitOrientation, SplitView};
use cuqui_core::theme::{self, Color, ColorSlot, Theme, ThemeStudio};
use cuqui_core::widgets::{HomeLayout, WidgetId};
use egui_glow::CallbackFn;
use servo::{OffscreenRenderingContext, WebView};
use winit::dpi::PhysicalSize;

use crate::spaces::SpaceId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChromeCommand {
    Load(String),
    Back,
    Forward,
    Reload,
    NewTab,
    CloseActiveTab,
    NextTab,
    PreviousTab,
    ActivateTab(u64),
    CloseTab(u64),
    SwitchSpace(usize),
    OpenStartPage,
    ReloadStartPage,
    ApplyTheme,
    ToggleTheme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Widgets,
    Sounds,
    Effects,
    SplitView,
}

pub struct ChromeContext<'a> {
    pub tabs: &'a crate::spaces::SpaceManager,
    pub webview: &'a WebView,
    pub webview_context: &'a Rc<OffscreenRenderingContext>,
    pub webview_rect: &'a Cell<egui::Rect>,
    pub last_webview_size: &'a Cell<(u32, u32)>,
}

pub struct ChromeUi {
    pub location: String,
    pub location_dirty: bool,
    pub focus_location: bool,

    pub palette_open: bool,
    pub palette_query: String,
    pub focus_palette: bool,
    palette_dirty: bool,
    pub quick_search: QuickSearch,
    pub history: Vec<(String, String)>,

    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub studio: ThemeStudio,
    pub studio_name: String,
    pub theme: Option<Theme>,
    pub layout: HomeLayout,
    pub sounds: KeyboardSoundSettings,
    pub effects: EffectsSettings,
    pub split: SplitView,

    commands: Vec<ChromeCommand>,
}

impl ChromeUi {
    pub fn new(theme: Option<Theme>, layout: HomeLayout) -> Self {
        let base = theme.clone().unwrap_or_default();
        Self {
            location: String::new(),
            location_dirty: false,
            focus_location: false,
            palette_open: false,
            palette_query: String::new(),
            focus_palette: false,
            palette_dirty: false,
            quick_search: QuickSearch::with_default_actions(),
            history: Vec::new(),
            settings_open: false,
            settings_tab: SettingsTab::Appearance,
            studio_name: base.name.clone(),
            studio: ThemeStudio::new(&base),
            theme,
            layout,
            sounds: KeyboardSoundSettings::default(),
            effects: EffectsSettings::default(),
            split: SplitView::new(),
            commands: Vec::new(),
        }
    }

    pub fn take_commands(&mut self) -> Vec<ChromeCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Updates the address bar from navigation, unless the user is editing it.
    pub fn set_location(&mut self, url: &str) {
        if !self.location_dirty {
            self.location = display_url(url);
        }
    }

    pub fn record_visit(&mut self, title: &str, url: &str) {
        if url.starts_with("data:") {
            return;
        }
        if let Some(entry) = self
            .history
            .iter_mut()
            .find(|(_, known_url)| known_url == url)
        {
            entry.0 = title.to_string();
            return;
        }
        self.history.insert(0, (title.to_string(), url.to_string()));
        self.history.truncate(50);
        self.palette_dirty = true;
    }

    pub fn toggle_palette(&mut self) {
        if self.palette_open {
            self.palette_open = false;
        } else {
            self.open_palette();
        }
    }

    pub fn open_palette(&mut self) {
        self.palette_open = true;
        self.palette_query.clear();
        self.focus_palette = true;
        self.palette_dirty = true;
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, context: &ChromeContext<'_>) {
        self.draw_tab_strip(ui, context.tabs);
        self.draw_toolbar(ui, context.tabs, context.webview);
        self.draw_palette(ui, context.tabs);
        self.draw_settings(ui, context.tabs);
        self.draw_webview_area(ui, context);
    }

    fn draw_tab_strip(&mut self, ui: &mut egui::Ui, tabs: &crate::spaces::SpaceManager) {
        let frame = egui::Frame::default()
            .fill(ui.style().visuals.window_fill)
            .inner_margin(4.0);
        egui::Panel::top("cuqui-tabs").frame(frame).show(ui, |ui| {
            ui.horizontal(|ui| {
                for space in SpaceId::ALL {
                    let active = tabs.active_space() == space;
                    if ui.selectable_label(active, space.label()).clicked() {
                        self.commands
                            .push(ChromeCommand::SwitchSpace(space.index()));
                    }
                }
                ui.separator();

                egui::ScrollArea::horizontal()
                    .max_height(24.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for tab in tabs.tabs_in_space(tabs.active_space()) {
                                let active = tab.id == tabs.active_tab_id();
                                let title = truncate(&tab.title, 22);
                                let response = ui.selectable_label(active, title);
                                if response.clicked() {
                                    self.commands.push(ChromeCommand::ActivateTab(tab.id));
                                }
                                if response.middle_clicked() {
                                    self.commands.push(ChromeCommand::CloseTab(tab.id));
                                }
                                if ui.small_button("x").clicked() {
                                    self.commands.push(ChromeCommand::CloseTab(tab.id));
                                }
                            }
                            if ui.button("+").on_hover_text("New tab (Ctrl+T)").clicked() {
                                self.commands.push(ChromeCommand::NewTab);
                            }
                        });
                    });
            });
        });
    }

    fn draw_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        tabs: &crate::spaces::SpaceManager,
        webview: &WebView,
    ) {
        let frame = egui::Frame::default()
            .fill(ui.style().visuals.window_fill)
            .inner_margin(4.0);
        egui::Panel::top("cuqui-toolbar")
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(webview.can_go_back(), egui::Button::new("<"))
                        .on_hover_text("Back (Alt+Left)")
                        .clicked()
                    {
                        self.commands.push(ChromeCommand::Back);
                    }
                    if ui
                        .add_enabled(webview.can_go_forward(), egui::Button::new(">"))
                        .on_hover_text("Forward (Alt+Right)")
                        .clicked()
                    {
                        self.commands.push(ChromeCommand::Forward);
                    }
                    if ui.button("R").on_hover_text("Reload (F5)").clicked() {
                        self.commands.push(ChromeCommand::Reload);
                    }

                    let reserved = 170.0;
                    let width = (ui.available_width() - reserved).max(160.0);
                    let location_id = egui::Id::unique("cuqui-location");
                    let response = ui.add_sized(
                        [width, 22.0],
                        egui::TextEdit::singleline(&mut self.location)
                            .id(location_id)
                            .hint_text("Search or enter address"),
                    );

                    if self.focus_location {
                        response.request_focus();
                        self.focus_location = false;
                    }
                    if response.changed() {
                        self.location_dirty = true;
                    }
                    if response.has_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Escape))
                    {
                        self.location_dirty = false;
                        if let Some(tab) = tabs.active_tab() {
                            self.location = display_url(&tab.url);
                        }
                    }
                    if response.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter))
                    {
                        let input = self.location.clone();
                        self.commands.push(ChromeCommand::Load(input));
                        self.location_dirty = false;
                    }

                    if ui
                        .small_button("Quick search")
                        .on_hover_text("Ctrl+K")
                        .clicked()
                    {
                        self.toggle_palette();
                    }
                    if ui.small_button("Settings").clicked() {
                        self.settings_open = !self.settings_open;
                    }
                });
            });
    }

    fn draw_palette(&mut self, ui: &mut egui::Ui, tabs: &crate::spaces::SpaceManager) {
        if !self.palette_open {
            return;
        }
        if self.palette_dirty {
            self.sync_palette_items(tabs);
            self.palette_dirty = false;
        }

        let mut open = true;
        let mut chosen: Option<PaletteTarget> = None;
        egui::Window::new("Quick search")
            .id(egui::Id::unique("cuqui-palette"))
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 90.0))
            .show(ui.ctx(), |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.palette_query)
                        .hint_text("Search tabs, history, actions...")
                        .desired_width(f32::INFINITY),
                );
                if self.focus_palette {
                    response.request_focus();
                    self.focus_palette = false;
                }
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    open = false;
                }

                let mut selected = None;
                for item in self.quick_search.results(&self.palette_query, 8) {
                    let label = format!("{}   ·   {}", item.title, item.kind.label());
                    if ui
                        .selectable_label(false, label)
                        .on_hover_text(&item.detail)
                        .clicked()
                    {
                        selected = Some(item.target.clone());
                    }
                }
                if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    selected = self
                        .quick_search
                        .results(&self.palette_query, 1)
                        .first()
                        .map(|item| item.target.clone());
                }
                if let Some(target) = selected {
                    chosen = Some(target);
                    open = false;
                }
            });

        if let Some(target) = chosen {
            self.queue_target(target);
        }
        self.palette_open = open;
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui, tabs: &crate::spaces::SpaceManager) {
        if !self.settings_open {
            return;
        }

        let mut open = true;
        egui::Window::new("cuqui settings")
            .id(egui::Id::unique("cuqui-settings"))
            .open(&mut open)
            .collapsible(false)
            .default_width(460.0)
            .show(ui.ctx(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (tab, label) in [
                        (SettingsTab::Appearance, "Appearance"),
                        (SettingsTab::Widgets, "Widgets"),
                        (SettingsTab::Sounds, "Sounds"),
                        (SettingsTab::Effects, "Effects"),
                        (SettingsTab::SplitView, "Split view"),
                    ] {
                        ui.selectable_value(&mut self.settings_tab, tab, label);
                    }
                });
                ui.separator();

                match self.settings_tab {
                    SettingsTab::Appearance => self.settings_appearance(ui),
                    SettingsTab::Widgets => self.settings_widgets(ui),
                    SettingsTab::Sounds => self.settings_sounds(ui),
                    SettingsTab::Effects => self.settings_effects(ui),
                    SettingsTab::SplitView => self.settings_split_view(ui),
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "Space: {} · {} tab(s)",
                        tabs.active_space().label(),
                        tabs.tabs().len()
                    ))
                    .small()
                    .weak(),
                );
            });
        self.settings_open = open;
    }

    fn settings_appearance(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Theme").strong());
        if ui
            .selectable_label(self.theme.is_none(), "Follow system")
            .clicked()
        {
            self.theme = None;
            self.commands.push(ChromeCommand::ApplyTheme);
        }
        ui.horizontal_wrapped(|ui| {
            for preset in theme::presets() {
                let selected = self
                    .theme
                    .as_ref()
                    .is_some_and(|current| current.id == preset.id);
                if ui.selectable_label(selected, &preset.name).clicked() {
                    self.studio = ThemeStudio::new(&preset);
                    self.studio_name = preset.name.clone();
                    self.theme = Some(preset);
                    self.commands.push(ChromeCommand::ApplyTheme);
                }
            }
        });

        ui.add_space(8.0);
        ui.label(egui::RichText::new("Theme Studio").strong());
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut self.studio_name);
        });
        for slot in ColorSlot::ALL {
            ui.horizontal(|ui| {
                ui.label(slot.label());
                let color = self.studio.color(slot);
                let mut rgb = [color.r, color.g, color.b];
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    self.studio
                        .set_color(slot, Color::rgb(rgb[0], rgb[1], rgb[2]));
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Apply").clicked() {
                self.studio.set_name(self.studio_name.clone());
                let applied = self.studio.apply();
                self.theme = Some(applied);
                self.commands.push(ChromeCommand::ApplyTheme);
            }
            if ui.button("Reset").clicked() {
                self.studio.reset();
            }
        });
    }

    fn settings_widgets(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Start page widgets").strong());
        for id in WidgetId::ALL {
            let mut enabled = self
                .layout
                .widget(id)
                .map(|widget| widget.enabled)
                .unwrap_or(false);
            if ui.checkbox(&mut enabled, id.label()).changed() {
                self.layout.set_enabled(id, enabled);
                self.commands.push(ChromeCommand::ReloadStartPage);
            }
        }
        ui.label(
            egui::RichText::new("Widgets render into the bundled start page.")
                .small()
                .weak(),
        );
    }

    fn settings_sounds(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.sounds.enabled, "Enable keyboard sounds");
        let packs = builtin_packs();
        let current = packs
            .iter()
            .find(|pack| pack.id == self.sounds.pack)
            .map(|pack| pack.name.clone())
            .unwrap_or_else(|| "None".to_string());
        egui::ComboBox::from_label("Pack")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for pack in packs {
                    ui.selectable_value(&mut self.sounds.pack, pack.id, pack.name);
                }
            });
        ui.add(egui::Slider::new(&mut self.sounds.volume, 0..=100).text("Volume"));
        ui.label(
            egui::RichText::new("The sound backend will be wired up next.")
                .small()
                .weak(),
        );
    }

    fn settings_effects(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.effects.enabled, "Enable browser effects");
        ui.add(egui::Slider::new(&mut self.effects.volume, 0..=100).text("Volume"));
        for effect in BrowserEffect::ALL {
            let mut enabled = self.effects.is_effect_enabled(effect);
            if ui.checkbox(&mut enabled, effect.label()).changed() {
                self.effects.set_effect_enabled(effect, enabled);
            }
        }
    }

    fn settings_split_view(&mut self, ui: &mut egui::Ui) {
        let mut enabled = self.split.is_enabled();
        if ui.checkbox(&mut enabled, "Enable split view").changed() {
            self.split.toggle();
        }
        ui.horizontal(|ui| {
            let mut orientation = self.split.orientation();
            ui.selectable_value(
                &mut orientation,
                SplitOrientation::SideBySide,
                SplitOrientation::SideBySide.label(),
            );
            ui.selectable_value(
                &mut orientation,
                SplitOrientation::Stacked,
                SplitOrientation::Stacked.label(),
            );
            if orientation != self.split.orientation() {
                self.split.set_orientation(orientation);
            }
        });
        let mut ratio = self.split.ratio();
        if ui
            .add(egui::Slider::new(&mut ratio, 0.2..=0.8).text("Pane ratio"))
            .changed()
        {
            self.split.set_ratio(ratio);
        }
        ui.label(
            egui::RichText::new(
                "Stores the layout only: two live panes need a second WebView surface.",
            )
            .small()
            .weak(),
        );
    }

    fn draw_webview_area(&mut self, ui: &mut egui::Ui, context: &ChromeContext<'_>) {
        let rect = ui.available_rect_before_wrap();
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }

        // Clicking the page should move keyboard focus away from the address
        // bar, but the area must not be an interactive egui widget: anything
        // egui "consumes" here is never forwarded to the WebView.
        let pressed_inside_page = ui.input(|input| input.pointer.any_pressed())
            && ui
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|position| rect.contains(position));
        if pressed_inside_page {
            ui.memory_mut(|memory| memory.surrender_focus(egui::Id::unique("cuqui-location")));
        }

        let pixels_per_point = ui.ctx().pixels_per_point();
        let width = (rect.width() * pixels_per_point).round().max(1.0) as u32;
        let height = (rect.height() * pixels_per_point).round().max(1.0) as u32;
        if context.last_webview_size.get() != (width, height) {
            context.last_webview_size.set((width, height));
            context.webview.resize(PhysicalSize::new(width, height));
        }
        context.webview.paint();

        if let Some(render_to_parent) = context.webview_context.render_to_parent_callback() {
            let callback = CallbackFn::new(move |info, painter| {
                let clip = info.viewport_in_pixels();
                let rect_in_parent = euclid::Rect::new(
                    euclid::Point2D::new(clip.left_px, clip.from_bottom_px),
                    euclid::Size2D::new(clip.width_px, clip.height_px),
                );
                render_to_parent(painter.gl(), rect_in_parent);
            });
            ui.painter().add(egui::PaintCallback {
                rect,
                callback: Arc::new(callback),
            });
        }

        context.webview_rect.set(rect);
    }

    fn sync_palette_items(&mut self, tabs: &crate::spaces::SpaceManager) {
        self.quick_search.clear_kind(PaletteItemKind::Tab);
        self.quick_search.clear_kind(PaletteItemKind::History);
        for tab in tabs.tabs() {
            self.quick_search.add(
                PaletteItemKind::Tab,
                tab.title.clone(),
                tab.url.clone(),
                PaletteTarget::Url(tab.url.clone()),
            );
        }
        for (title, url) in &self.history {
            self.quick_search.add(
                PaletteItemKind::History,
                title.clone(),
                url.clone(),
                PaletteTarget::Url(url.clone()),
            );
        }
    }

    fn queue_target(&mut self, target: PaletteTarget) {
        match target {
            PaletteTarget::Url(url) => self.commands.push(ChromeCommand::Load(url)),
            PaletteTarget::Action(action) => {
                let command = match action {
                    PaletteAction::NewTab => ChromeCommand::NewTab,
                    PaletteAction::CloseTab => ChromeCommand::CloseActiveTab,
                    PaletteAction::NextTab => ChromeCommand::NextTab,
                    PaletteAction::PreviousTab => ChromeCommand::PreviousTab,
                    PaletteAction::Reload => ChromeCommand::Reload,
                    PaletteAction::Back => ChromeCommand::Back,
                    PaletteAction::Forward => ChromeCommand::Forward,
                    PaletteAction::OpenStartPage => ChromeCommand::OpenStartPage,
                    PaletteAction::SwitchSpace(index) => ChromeCommand::SwitchSpace(index as usize),
                    PaletteAction::ToggleTheme => ChromeCommand::ToggleTheme,
                };
                self.commands.push(command);
            }
        }
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut result: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    result.push('…');
    result
}

/// Short, readable form of a URL for the address bar.
fn display_url(url: &str) -> String {
    if url.starts_with("data:text/html") {
        "cuqui://start".to_string()
    } else {
        url.to_string()
    }
}
