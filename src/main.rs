//! cuqui - a tiny browser shell built on the Servo web engine.
//!
//! Adapted from Servo's official embedding example `winit_minimal`:
//! <https://github.com/servo/servo/blob/main/components/servo/examples/winit_minimal.rs>

mod bangs;
mod input;
mod spaces;
mod start_page;

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use euclid::Scale;
use servo::{
    Cursor, InputEvent, KeyboardEvent, MouseButtonEvent, MouseLeftViewportEvent, MouseMoveEvent,
    Servo, ServoBuilder, WebView, WebViewBuilder, WheelDelta, WheelEvent, WheelMode,
    WindowRenderingContext,
};
use spaces::{SpaceId, SpaceManager};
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install crypto provider");

    let home_url = start_page::start_page_url();

    // cuqui [url | search terms | !bang terms]
    let url = match std::env::args().nth(1) {
        Some(input) => bangs::resolve_input(&input),
        None => home_url.clone(),
    };

    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new(&event_loop, url, home_url);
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
    rendering_context: Rc<WindowRenderingContext>,
    webviews: RefCell<Vec<WebView>>,
    home_url: Url,
    tabs: RefCell<SpaceManager>,
    cursor_position: Cell<DevicePoint>,
    modifiers: Cell<ModifiersState>,
}

impl AppState {
    fn handle_keyboard_input(&self, event: &winit::event::KeyEvent) {
        let webviews = self.webviews.borrow();
        let Some(webview) = webviews.last() else {
            return;
        };

        if self.handle_shortcut(webview, event) {
            return;
        }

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
    fn handle_shortcut(&self, webview: &WebView, event: &winit::event::KeyEvent) -> bool {
        if event.state != ElementState::Pressed || event.repeat {
            return false;
        }
        let modifiers = self.modifiers.get();
        let now = now_ms();

        if modifiers.control_key() && !modifiers.alt_key() {
            if let PhysicalKey::Code(code) = event.physical_key {
                match code {
                    WinitKeyCode::KeyR => {
                        webview.reload();
                        return true;
                    }
                    WinitKeyCode::KeyT => {
                        let mut tabs = self.tabs.borrow_mut();
                        tabs.open_tab("Start Page", self.home_url.as_str(), now);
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
                            tabs.open_tab("Start Page", self.home_url.as_str(), now);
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
                    webview.load(self.home_url.clone());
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
                webview.load(self.home_url.clone());
                true
            }
            _ => false,
        }
    }
}

impl servo::WebViewDelegate for AppState {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }

    fn notify_url_changed(&self, _: WebView, url: Url) {
        let mut tabs = self.tabs.borrow_mut();
        let active = tabs.active_tab_id();
        tabs.update_tab(active, None, Some(url.as_str()), now_ms());
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        let title = title.unwrap_or_else(|| "cuqui".to_owned());
        self.window.set_title(&title);

        let mut tabs = self.tabs.borrow_mut();
        let active = tabs.active_tab_id();
        tabs.update_tab(active, Some(&title), None, now_ms());
    }

    fn notify_cursor_changed(&self, _: WebView, cursor: Cursor) {
        self.window.set_cursor_visible(cursor != Cursor::None);
        self.window.set_cursor(convert_cursor(cursor));
    }
}

enum App {
    Initial {
        waker: Waker,
        url: Url,
        home_url: Url,
    },
    Running(Rc<AppState>),
}

impl App {
    fn new(event_loop: &EventLoop<WakerEvent>, url: Url, home_url: Url) -> Self {
        Self::Initial {
            waker: Waker::new(event_loop),
            url,
            home_url,
        }
    }
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Self::Initial {
            waker,
            url,
            home_url,
        } = self
        {
            let waker = waker.clone();
            let url = url.clone();
            let home_url = home_url.clone();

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

            let rendering_context = Rc::new(
                WindowRenderingContext::new(display_handle, window_handle, window.inner_size())
                    .expect("Could not create RenderingContext for window."),
            );

            let _ = rendering_context.make_current();

            let servo = ServoBuilder::default()
                .event_loop_waker(Box::new(waker))
                .build();
            servo.setup_logging();

            let tabs = RefCell::new(SpaceManager::new(home_url.as_str(), now_ms()));

            let app_state = Rc::new(AppState {
                window,
                servo,
                rendering_context,
                webviews: Default::default(),
                home_url,
                tabs,
                cursor_position: Cell::default(),
                modifiers: Cell::default(),
            });

            // Make a new WebView and assign the `AppState` as the delegate.
            let webview =
                WebViewBuilder::new(&app_state.servo, app_state.rendering_context.clone())
                    .url(url)
                    .hidpi_scale_factor(Scale::new(app_state.window.scale_factor() as f32))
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

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                if let Self::Running(state) = self {
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.paint();
                        state.rendering_context.present();
                    }
                }
            }
            WindowEvent::Resized(new_size) => {
                if let Self::Running(state) = self {
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.resize(new_size);
                    }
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
            WindowEvent::ModifiersChanged(modifiers) => {
                if let Self::Running(state) = self {
                    state.modifiers.set(modifiers.state());
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Self::Running(state) = self {
                    state.handle_keyboard_input(&event);
                }
            }
            WindowEvent::Ime(ime) => {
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
                    let point = DevicePoint::new(position.x as f32, position.y as f32);
                    state.cursor_position.set(point);
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
                            point.into(),
                        )));
                    }
                }
            }
            WindowEvent::CursorLeft { .. } => {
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
                if let Self::Running(state) = self {
                    if let Some(webview) = state.webviews.borrow().last() {
                        webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                            convert_mouse_button_action(button_state),
                            convert_mouse_button(button),
                            state.cursor_position.get().into(),
                        )));
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Self::Running(state) = self {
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
                            state.cursor_position.get().into(),
                            convert_modifiers(state.modifiers.get()),
                        )));
                    }
                }
            }
            _ => (),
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
