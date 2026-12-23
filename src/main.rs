//! cuqui - a tiny browser shell built on the Servo web engine.
//!
//! The page is rendered by Servo into an offscreen context; the browser chrome
//! (tab strip, toolbar, palette, settings) is drawn with egui on top.

mod bangs;
mod chrome;
mod input;
mod spaces;
mod start_page;

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use chrome::{ChromeCommand, ChromeContext, ChromeUi};
use cuqui_core::onboarding::Onboarding;
use cuqui_core::prefs::Prefs;
use cuqui_core::theme::{self, Theme};
use cuqui_core::widgets::HomeLayout;
use egui_glow::EguiGlow;
use euclid::Scale;
use servo::{
    Cursor, InputEvent, KeyboardEvent, MouseButtonEvent, MouseLeftViewportEvent, MouseMoveEvent,
    OffscreenRenderingContext, Preferences, RenderingContext, Servo, ServoBuilder,
    UserContentManager, UserScript, WebView, WebViewBuilder, WheelDelta, WheelEvent, WheelMode,
    WindowRenderingContext,
};
use spaces::{SpaceId, SpaceManager};
use start_page::StartPageOptions;
use tracing::warn;
use url::Url;
use webrender_api::units::DevicePoint;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Ime, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{
    Key as WinitKey, KeyCode as WinitKeyCode, ModifiersState, NamedKey as WinitNamedKey,
    PhysicalKey,
};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::Window;

use crate::input::{
    convert_code, convert_cursor, convert_key, convert_key_state, convert_location,
    convert_modifiers, convert_mouse_button, convert_mouse_button_action,
};

// Lets Windows pick the discrete GPU (NVIDIA/AMD) instead of the integrated one.
// Surfman asks for this to be declared at the root of the embedding crate.
surfman::declare_surfman!();

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

fn prefs_path() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(directory) => PathBuf::from(directory).join("cuqui").join("prefs.txt"),
        None => PathBuf::from("cuqui-prefs.txt"),
    }
}

fn load_prefs(path: &Path) -> Prefs {
    std::fs::read_to_string(path)
        .map(|text| Prefs::parse(&text))
        .unwrap_or_default()
}

fn save_prefs(path: &Path, prefs: &Prefs) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, prefs.format());
}

struct Cli {
    /// URL, search terms or `!bang` query (all positional words joined).
    input: Option<String>,
    theme: Option<String>,
}

fn parse_cli() -> Cli {
    let mut theme = None;
    let mut words = Vec::new();
    let mut arguments = std::env::args().skip(1);

    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--theme" => theme = arguments.next(),
            other => words.push(other.to_string()),
        }
    }

    Cli {
        input: (!words.is_empty()).then(|| words.join(" ")),
        theme,
    }
}

/// Everything the shell needs before the event loop starts.
#[derive(Clone)]
struct ShellConfig {
    home_url: Url,
    initial_url: Url,
    theme: Option<Theme>,
    layout: HomeLayout,
    prefs: Prefs,
    prefs_path: PathBuf,
    onboarding_pending: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install crypto provider");

    let cli = parse_cli();
    let prefs_path = prefs_path();
    let mut prefs = load_prefs(&prefs_path);

    if let Some(id) = cli.theme.as_deref() {
        if theme::find(id).is_some() {
            prefs.set("theme.id", id);
            save_prefs(&prefs_path, &prefs);
        }
    }
    let theme = prefs.get("theme.id").and_then(theme::find);

    let onboarding_pending = !prefs.get_bool("onboarding.completed").unwrap_or(false);
    let onboarding = onboarding_pending.then(Onboarding::new);
    let layout = HomeLayout::default();

    let home_url = start_page::start_page_url(&StartPageOptions {
        theme: theme.as_ref(),
        onboarding: onboarding.as_ref(),
        layout: &layout,
    });

    // cuqui [url | search terms | !bang terms]
    let initial_url = match &cli.input {
        Some(input) => bangs::resolve_input(input),
        None => home_url.clone(),
    };

    let config = ShellConfig {
        home_url,
        initial_url,
        theme,
        layout,
        prefs,
        prefs_path,
        onboarding_pending,
    };

    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new(&event_loop, config);
    Ok(event_loop.run_app(&mut app)?)
}

fn load_active_tab(webview: &WebView, tabs: &SpaceManager) {
    if let Some(tab) = tabs.active_tab() {
        if let Ok(url) = Url::parse(&tab.url) {
            webview.load(url);
        }
    }
}

struct AppState {
    window: Window,
    servo: Servo,
    window_rendering_context: Rc<WindowRenderingContext>,
    webview_context: Rc<OffscreenRenderingContext>,
    egui: RefCell<EguiGlow>,
    chrome: RefCell<ChromeUi>,
    webviews: RefCell<Vec<WebView>>,
    home_url: RefCell<Url>,
    tabs: RefCell<SpaceManager>,
    prefs: RefCell<Prefs>,
    prefs_path: PathBuf,
    onboarding_pending: Cell<bool>,
    debug_js_done: Cell<bool>,
    cursor_position: Cell<DevicePoint>,
    modifiers: Cell<ModifiersState>,
    webview_rect: Cell<egui::Rect>,
    last_webview_size: Cell<(u32, u32)>,
}

impl AppState {
    /// Converts a window position (physical pixels) into WebView-local pixels.
    fn to_webview_point(&self, position: DevicePoint) -> Option<DevicePoint> {
        let rect = self.webview_rect.get();
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return None;
        }
        let scale = self.window.scale_factor() as f32;
        let x = position.x - rect.min.x * scale;
        let y = position.y - rect.min.y * scale;
        if x < 0.0 || y < 0.0 || x > rect.width() * scale || y > rect.height() * scale {
            return None;
        }
        Some(DevicePoint::new(x, y))
    }

    fn forward_keyboard(&self, event: &winit::event::KeyEvent) {
        let webviews = self.webviews.borrow();
        let Some(webview) = webviews.last() else {
            return;
        };

        let Some(key) = convert_key(event.logical_key.clone()) else {
            return;
        };
        let code = match event.physical_key {
            PhysicalKey::Code(code) => convert_code(code),
            PhysicalKey::Unidentified(_) => servo::Code::Unidentified,
        };

        let keyboard_event = KeyboardEvent::new_without_event(
            convert_key_state(event.state),
            key,
            code,
            convert_location(event.location),
            convert_modifiers(self.modifiers.get()),
            event.repeat,
            false,
        );
        webview.notify_input_event(InputEvent::Keyboard(keyboard_event));
    }

    /// Handles browser-level shortcuts. Returns `true` when the event was
    /// consumed and should not be forwarded to the page.
    fn handle_shortcut(&self, event: &winit::event::KeyEvent) -> bool {
        if event.state != ElementState::Pressed || event.repeat {
            return false;
        }
        let webviews = self.webviews.borrow();
        let Some(webview) = webviews.last() else {
            return false;
        };
        let modifiers = self.modifiers.get();
        let now = now_ms();

        if modifiers.control_key() && !modifiers.alt_key() {
            if let PhysicalKey::Code(code) = event.physical_key {
                match code {
                    WinitKeyCode::KeyK => {
                        self.chrome.borrow_mut().toggle_palette();
                        self.window.request_redraw();
                        return true;
                    }
                    WinitKeyCode::KeyL => {
                        self.chrome.borrow_mut().focus_location = true;
                        self.window.request_redraw();
                        return true;
                    }
                    WinitKeyCode::KeyR => {
                        webview.reload();
                        return true;
                    }
                    WinitKeyCode::KeyT => {
                        let mut tabs = self.tabs.borrow_mut();
                        tabs.open_tab("Start Page", self.home_url.borrow().to_string(), now);
                        load_active_tab(webview, &tabs);
                        return true;
                    }
                    WinitKeyCode::KeyW => {
                        let mut tabs = self.tabs.borrow_mut();
                        let active = tabs.active_tab_id();
                        tabs.close_tab(active, now);
                        load_active_tab(webview, &tabs);
                        return true;
                    }
                    WinitKeyCode::Digit1 | WinitKeyCode::Digit2 | WinitKeyCode::Digit3 => {
                        let index = match code {
                            WinitKeyCode::Digit1 => 0,
                            WinitKeyCode::Digit2 => 1,
                            _ => 2,
                        };
                        let space = SpaceId::from_index(index).expect("valid space index");
                        let mut tabs = self.tabs.borrow_mut();
                        if tabs.switch_space(space, now).is_none() {
                            tabs.open_tab("Start Page", self.home_url.borrow().to_string(), now);
                        }
                        load_active_tab(webview, &tabs);
                        return true;
                    }
                    WinitKeyCode::Tab => {
                        let mut tabs = self.tabs.borrow_mut();
                        tabs.cycle_tab(!modifiers.shift_key(), now);
                        load_active_tab(webview, &tabs);
                        return true;
                    }
                    _ => {}
                }
            }
        }

        if modifiers.alt_key() {
            match &event.logical_key {
                WinitKey::Named(WinitNamedKey::ArrowLeft) => {
                    let _ = webview.go_back(1);
                    return true;
                }
                WinitKey::Named(WinitNamedKey::ArrowRight) => {
                    let _ = webview.go_forward(1);
                    return true;
                }
                WinitKey::Named(WinitNamedKey::Home) => {
                    webview.load(self.home_url.borrow().clone());
                    return true;
                }
                _ => {}
            }
        }

        match &event.logical_key {
            WinitKey::Named(WinitNamedKey::F5) => {
                webview.reload();
                true
            }
            WinitKey::Named(WinitNamedKey::F6) => {
                self.cycle_theme(webview);
                true
            }
            WinitKey::Named(WinitNamedKey::BrowserBack) => {
                let _ = webview.go_back(1);
                true
            }
            WinitKey::Named(WinitNamedKey::BrowserForward) => {
                let _ = webview.go_forward(1);
                true
            }
            WinitKey::Named(WinitNamedKey::BrowserRefresh) => {
                webview.reload();
                true
            }
            WinitKey::Named(WinitNamedKey::BrowserHome) => {
                webview.load(self.home_url.borrow().clone());
                true
            }
            _ => false,
        }
    }

    fn build_start_page(&self, onboarding: Option<&Onboarding>) -> Url {
        let chrome = self.chrome.borrow();
        start_page::start_page_url(&StartPageOptions {
            theme: chrome.theme.as_ref(),
            onboarding,
            layout: &chrome.layout,
        })
    }

    /// Cycles through the built-in themes, persists the choice and applies it.
    fn cycle_theme(&self, webview: &WebView) {
        let presets = theme::presets();
        let next = {
            let chrome = self.chrome.borrow();
            let index = chrome
                .theme
                .as_ref()
                .and_then(|theme| presets.iter().position(|preset| preset.id == theme.id))
                .map(|index| (index + 1) % presets.len())
                .unwrap_or(0);
            presets[index].clone()
        };
        self.chrome.borrow_mut().theme = Some(next);
        self.apply_theme(webview);
    }

    fn apply_theme(&self, webview: &WebView) {
        let theme = self.chrome.borrow().theme.clone();

        if let Ok(egui) = self.egui.try_borrow_mut() {
            match &theme {
                Some(theme) => {
                    let mut visuals = if theme.dark {
                        egui::Visuals::dark()
                    } else {
                        egui::Visuals::light()
                    };
                    visuals.selection.bg_fill =
                        egui::Color32::from_rgb(theme.accent.r, theme.accent.g, theme.accent.b);
                    egui.egui_ctx.set_visuals(visuals);
                }
                None => egui.egui_ctx.set_theme(egui::ThemePreference::System),
            }
        }

        if let Ok(mut prefs) = self.prefs.try_borrow_mut() {
            match &theme {
                Some(theme) => prefs.set("theme.id", theme.id.as_str()),
                None => {
                    prefs.remove("theme.id");
                }
            }
            save_prefs(&self.prefs_path, &prefs);
        }

        let url = self.build_start_page(None);
        *self.home_url.borrow_mut() = url.clone();
        if webview
            .url()
            .map(|url| url.scheme() == "data")
            .unwrap_or(false)
        {
            webview.load(url);
        }
    }

    fn complete_onboarding(&self) {
        self.onboarding_pending.set(false);
        if let Ok(mut prefs) = self.prefs.try_borrow_mut() {
            prefs.set_bool("onboarding.completed", true);
            save_prefs(&self.prefs_path, &prefs);
        }
        let url = self.build_start_page(None);
        *self.home_url.borrow_mut() = url;
    }

    fn process_commands(&self, webview: &WebView) {
        let commands = self.chrome.borrow_mut().take_commands();
        for command in commands {
            match command {
                ChromeCommand::Load(input) => {
                    if input.trim() == "cuqui://start" {
                        webview.load(self.home_url.borrow().clone());
                    } else {
                        webview.load(bangs::resolve_input(&input));
                    }
                }
                ChromeCommand::Back => {
                    let _ = webview.go_back(1);
                }
                ChromeCommand::Forward => {
                    let _ = webview.go_forward(1);
                }
                ChromeCommand::Reload => webview.reload(),
                ChromeCommand::NewTab => {
                    let mut tabs = self.tabs.borrow_mut();
                    tabs.open_tab("Start Page", self.home_url.borrow().to_string(), now_ms());
                    load_active_tab(webview, &tabs);
                }
                ChromeCommand::CloseActiveTab => {
                    let mut tabs = self.tabs.borrow_mut();
                    let active = tabs.active_tab_id();
                    tabs.close_tab(active, now_ms());
                    load_active_tab(webview, &tabs);
                }
                ChromeCommand::NextTab => {
                    let mut tabs = self.tabs.borrow_mut();
                    tabs.cycle_tab(true, now_ms());
                    load_active_tab(webview, &tabs);
                }
                ChromeCommand::PreviousTab => {
                    let mut tabs = self.tabs.borrow_mut();
                    tabs.cycle_tab(false, now_ms());
                    load_active_tab(webview, &tabs);
                }
                ChromeCommand::ActivateTab(id) => {
                    let mut tabs = self.tabs.borrow_mut();
                    tabs.activate_tab(id, now_ms());
                    load_active_tab(webview, &tabs);
                }
                ChromeCommand::CloseTab(id) => {
                    let mut tabs = self.tabs.borrow_mut();
                    tabs.close_tab(id, now_ms());
                    load_active_tab(webview, &tabs);
                }
                ChromeCommand::SwitchSpace(index) => {
                    let space = SpaceId::from_index(index).unwrap_or(SpaceId::Personal);
                    let mut tabs = self.tabs.borrow_mut();
                    if tabs.switch_space(space, now_ms()).is_none() {
                        tabs.open_tab("Start Page", self.home_url.borrow().to_string(), now_ms());
                    }
                    load_active_tab(webview, &tabs);
                }
                ChromeCommand::OpenStartPage | ChromeCommand::ReloadStartPage => {
                    webview.load(self.home_url.borrow().clone());
                }
                ChromeCommand::ApplyTheme => self.apply_theme(webview),
                ChromeCommand::ToggleTheme => self.cycle_theme(webview),
            }
        }
    }

    /// Debug aid: with `CUQUI_SCREENSHOT=<path>` set, writes the composed frame
    /// (page + chrome) to a PNG and exits. Used to check rendering headlessly.
    fn capture_debug_frame(&self) {
        use std::sync::OnceLock;
        use std::time::Instant;

        let Some(path) = std::env::var_os("CUQUI_SCREENSHOT") else {
            return;
        };
        static START: OnceLock<Instant> = OnceLock::new();
        let start = START.get_or_init(Instant::now);
        let delay = std::env::var("CUQUI_SCREENSHOT_DELAY")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .map(std::time::Duration::from_secs)
            .unwrap_or(std::time::Duration::from_secs(4));
        if start.elapsed() < delay {
            // Give the page time to load, then capture on a later frame.
            self.window.request_redraw();
            return;
        }
        let size = self.window.inner_size();
        let rect = webrender_api::units::DeviceIntRect::from_size(
            webrender_api::units::DeviceIntSize::new(size.width as i32, size.height as i32),
        );
        if let Some(image) = self.window_rendering_context.read_to_image(rect) {
            let _ = image.save(std::path::Path::new(&path));
            std::process::exit(0);
        }
        warn!("Failed to read the rendered frame for CUQUI_SCREENSHOT");
    }

    fn redraw(&self) {
        let webviews = self.webviews.borrow();
        let Some(webview) = webviews.last() else {
            return;
        };
        let window = &self.window;

        let _ = self.window_rendering_context.make_current();
        {
            let tabs = self.tabs.borrow();
            let mut chrome = self.chrome.borrow_mut();
            let mut egui = self.egui.borrow_mut();

            egui.run(window, |ui| {
                let context = ChromeContext {
                    tabs: &tabs,
                    webview,
                    webview_context: &self.webview_context,
                    webview_rect: &self.webview_rect,
                    last_webview_size: &self.last_webview_size,
                };
                chrome.draw(ui, &context);
            });

            self.window_rendering_context.prepare_for_rendering();
            egui.paint(window);
            self.capture_debug_frame();
            self.window_rendering_context.present();
        }

        self.process_commands(webview);
    }
}

impl servo::WebViewDelegate for AppState {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }

    fn notify_url_changed(&self, _: WebView, url: Url) {
        if self.onboarding_pending.get() && url.scheme() != "data" {
            self.complete_onboarding();
        }

        let title = self
            .tabs
            .try_borrow()
            .ok()
            .and_then(|tabs| tabs.active_tab().map(|tab| tab.title.clone()))
            .unwrap_or_default();
        if let Ok(mut chrome) = self.chrome.try_borrow_mut() {
            chrome.set_location(url.as_str());
            chrome.record_visit(&title, url.as_str());
        }

        if let Ok(mut tabs) = self.tabs.try_borrow_mut() {
            let active = tabs.active_tab_id();
            tabs.update_tab(active, None, Some(url.as_str()), now_ms());
        }
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        let title = title.unwrap_or_else(|| "cuqui".to_owned());
        self.window.set_title(&title);

        if let Ok(mut tabs) = self.tabs.try_borrow_mut() {
            let active = tabs.active_tab_id();
            tabs.update_tab(active, Some(&title), None, now_ms());
        }
    }

    fn notify_cursor_changed(&self, _: WebView, cursor: Cursor) {
        self.window.set_cursor_visible(cursor != Cursor::None);
        self.window.set_cursor(convert_cursor(cursor));
    }

    fn show_console_message(&self, _: WebView, level: servo::ConsoleLogLevel, message: String) {
        log::log!(
            target: "cuqui::console",
            log::Level::from(level),
            "{message}"
        );
    }

    fn notify_load_status_changed(&self, webview: WebView, status: servo::LoadStatus) {
        if status != servo::LoadStatus::Complete || self.debug_js_done.get() {
            return;
        }
        let Some(script) = std::env::var_os("CUQUI_DEBUG_JS") else {
            return;
        };
        self.debug_js_done.set(true);
        webview.evaluate_javascript(script.to_string_lossy().to_string(), |result| {
            log::error!(target: "cuqui::debug", "CUQUI_DEBUG_JS => {result:?}");
        });
    }
}

enum App {
    Initial { waker: Waker, config: ShellConfig },
    Running(Rc<AppState>),
}

impl App {
    fn new(event_loop: &EventLoop<WakerEvent>, config: ShellConfig) -> Self {
        Self::Initial {
            waker: Waker::new(event_loop),
            config,
        }
    }
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Self::Initial { waker, config } = self {
            let waker = waker.clone();
            let config = config.clone();

            let display_handle = event_loop
                .display_handle()
                .expect("Failed to get display handle");
            let window = event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("cuqui")
                        .with_inner_size(LogicalSize::new(1280.0, 800.0)),
                )
                .expect("Failed to create winit Window");
            let window_handle = window.window_handle().expect("Failed to get window handle");

            let window_rendering_context = Rc::new(
                WindowRenderingContext::new(display_handle, window_handle, window.inner_size())
                    .expect("Could not create RenderingContext for window."),
            );
            let _ = window_rendering_context.make_current();
            let webview_context =
                Rc::new(window_rendering_context.offscreen_context(window.inner_size()));

            // Servo ships a native IntersectionObserver implementation, but it
            // is disabled by default in 0.9.0. Enable it; the compat.js shim
            // only installs a polyfill when the native API is missing.
            let mut preferences = Preferences::default();
            preferences.dom_intersection_observer_enabled = true;

            let servo = ServoBuilder::default()
                .preferences(preferences)
                .event_loop_waker(Box::new(waker))
                .build();
            servo.setup_logging();

            // Inject the compatibility shims (e.g. IntersectionObserver) into every page.
            let user_content_manager = Rc::new(UserContentManager::new(&servo));
            user_content_manager.add_script(Rc::new(UserScript::new(
                include_str!("../assets/compat.js").to_string(),
                None,
            )));

            let egui = EguiGlow::new(
                event_loop,
                window_rendering_context.glow_gl_api(),
                None,
                None,
                false,
            );
            if let Some(theme) = config.theme.as_ref() {
                let mut visuals = if theme.dark {
                    egui::Visuals::dark()
                } else {
                    egui::Visuals::light()
                };
                visuals.selection.bg_fill =
                    egui::Color32::from_rgb(theme.accent.r, theme.accent.g, theme.accent.b);
                egui.egui_ctx.set_visuals(visuals);
            }

            let mut chrome = ChromeUi::new(config.theme, config.layout);
            // Debug aid for screenshot runs: CUQUI_DEBUG_UI=settings|palette.
            match std::env::var("CUQUI_DEBUG_UI").as_deref() {
                Ok("settings") => chrome.settings_open = true,
                Ok("palette") => chrome.open_palette(),
                _ => {}
            }
            let start_url = config.home_url.as_str().to_string();

            let app_state = Rc::new(AppState {
                window,
                servo,
                window_rendering_context,
                webview_context: webview_context.clone(),
                egui: RefCell::new(egui),
                chrome: RefCell::new(chrome),
                webviews: Default::default(),
                home_url: RefCell::new(config.home_url),
                tabs: RefCell::new(SpaceManager::new(start_url, now_ms())),
                prefs: RefCell::new(config.prefs),
                prefs_path: config.prefs_path,
                onboarding_pending: Cell::new(config.onboarding_pending),
                debug_js_done: Cell::new(false),
                cursor_position: Cell::default(),
                modifiers: Cell::default(),
                webview_rect: Cell::new(egui::Rect::ZERO),
                last_webview_size: Cell::new((0, 0)),
            });

            // Make a new WebView and assign the `AppState` as the delegate.
            let webview = WebViewBuilder::new(&app_state.servo, webview_context)
                .url(config.initial_url)
                .hidpi_scale_factor(Scale::new(app_state.window.scale_factor() as f32))
                .user_content_manager(user_content_manager)
                .delegate(app_state.clone())
                .build();

            app_state.webviews.borrow_mut().push(webview);
            *self = Self::Running(app_state);
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: WakerEvent) {
        if let Self::Running(state) = self {
            state.servo.spin_event_loop();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        if let Self::Running(state) = self {
            state.servo.spin_event_loop();
        }

        // Structural events are handled regardless of egui.
        match &event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    if let Self::Running(state) = self {
                        state.window_rendering_context.resize(*new_size);
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                if let Self::Running(state) = self {
                    state.modifiers.set(modifiers.state());
                }
            }
            _ => {}
        }

        // egui sees every event first.
        let consumed = if let Self::Running(state) = self {
            let response = state
                .egui
                .borrow_mut()
                .on_window_event(&state.window, &event);
            if response.repaint && event != WindowEvent::RedrawRequested {
                state.window.request_redraw();
            }
            response.consumed
        } else {
            false
        };

        match event {
            WindowEvent::CloseRequested
            | WindowEvent::Resized(_)
            | WindowEvent::ModifiersChanged(_) => {}
            WindowEvent::RedrawRequested => {
                if let Self::Running(state) = self {
                    state.redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Self::Running(state) = self {
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.set_hidpi_scale_factor(Scale::new(scale_factor as f32));
                    }
                }
            }
            WindowEvent::Focused(focused) => {
                if let Self::Running(state) = self {
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.set_focused(focused);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Self::Running(state) = self {
                    if !state.handle_shortcut(&event) && !consumed {
                        state.forward_keyboard(&event);
                    }
                }
            }
            WindowEvent::Ime(ime) => {
                if consumed {
                    return;
                }
                if let Self::Running(state) = self {
                    if let Some(webview) = state.webviews.borrow().last() {
                        match ime {
                            Ime::Commit(text) => {
                                webview.notify_input_event(InputEvent::Ime(
                                    servo::ImeEvent::Commit(text),
                                ));
                            }
                            Ime::Disabled => {
                                webview.notify_input_event(InputEvent::Ime(
                                    servo::ImeEvent::Dismissed,
                                ));
                            }
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Self::Running(state) = self {
                    let position = DevicePoint::new(position.x as f32, position.y as f32);
                    state.cursor_position.set(position);
                    if consumed {
                        return;
                    }
                    let Some(local) = state.to_webview_point(position) else {
                        return;
                    };
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
                            local.into(),
                        )));
                    }
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if consumed {
                    return;
                }
                if let Self::Running(state) = self {
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.notify_input_event(InputEvent::MouseLeftViewport(
                            MouseLeftViewportEvent {
                                focus_moving_to_another_iframe: false,
                            },
                        ));
                    }
                }
            }
            WindowEvent::MouseInput {
                state: button_state,
                button,
                ..
            } => {
                if consumed {
                    return;
                }
                if let Self::Running(state) = self {
                    let Some(local) = state.to_webview_point(state.cursor_position.get()) else {
                        return;
                    };
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                            convert_mouse_button_action(button_state),
                            convert_mouse_button(button),
                            local.into(),
                        )));
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if consumed {
                    return;
                }
                if let Self::Running(state) = self {
                    let Some(local) = state.to_webview_point(state.cursor_position.get()) else {
                        return;
                    };
                    if let Some(webview) = state.webviews.borrow().last() {
                        let (delta_x, delta_y, mode) = match delta {
                            MouseScrollDelta::LineDelta(dx, dy) => {
                                ((dx * 76.0) as f64, (dy * 76.0) as f64, WheelMode::DeltaLine)
                            }
                            MouseScrollDelta::PixelDelta(delta) => {
                                (delta.x, delta.y, WheelMode::DeltaPixel)
                            }
                        };

                        webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(
                            WheelDelta {
                                x: delta_x,
                                y: delta_y,
                                z: 0.0,
                                mode,
                            },
                            local.into(),
                            convert_modifiers(state.modifiers.get()),
                        )));
                    }
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
struct Waker(EventLoopProxy<WakerEvent>);

#[derive(Debug)]
struct WakerEvent;

impl Waker {
    fn new(event_loop: &EventLoop<WakerEvent>) -> Self {
        Self(event_loop.create_proxy())
    }
}

impl embedder_traits::EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn embedder_traits::EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        if let Err(error) = self.0.send_event(WakerEvent) {
            warn!(?error, "Failed to wake event loop");
        }
    }
}
