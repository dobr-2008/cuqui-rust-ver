//! cuqui - a tiny browser shell built on the Servo web engine.
//!
//! Adapted from Servo's official embedding example `winit_minimal`:
//! <https://github.com/servo/servo/blob/main/components/servo/examples/winit_minimal.rs>

mod input;

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::rc::Rc;

use euclid::Scale;
use servo::{
    Cursor, InputEvent, KeyboardEvent, MouseButtonEvent, MouseLeftViewportEvent, MouseMoveEvent,
    Servo, ServoBuilder, WebView, WebViewBuilder, WheelDelta, WheelEvent, WheelMode,
    WindowRenderingContext,
};
use tracing::warn;
use url::Url;
use webrender_api::units::DevicePoint;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Ime, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamedKey, PhysicalKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::Window;

use crate::input::{
    convert_code, convert_cursor, convert_key, convert_key_state, convert_location,
    convert_modifiers, convert_mouse_button, convert_mouse_button_action,
};

const DEFAULT_URL: &str = "https://servo.org";

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install crypto provider");

    // cuqui [url]
    let url = match std::env::args().nth(1) {
        Some(argument) => Url::parse(&argument)?,
        None => Url::parse(DEFAULT_URL).expect("Default URL is valid"),
    };

    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new(&event_loop, url);
    Ok(event_loop.run_app(&mut app)?)
}

struct AppState {
    window: Window,
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    webviews: RefCell<Vec<WebView>>,
    home_url: Url,
    cursor_position: Cell<DevicePoint>,
    modifiers: Cell<ModifiersState>,
}

impl AppState {
    fn handle_keyboard_input(&self, event: &winit::event::KeyEvent) {
        let webviews = self.webviews.borrow();
        let Some(webview) = webviews.last() else {
            return;
        };
        let modifiers = self.modifiers.get();

        // Browser-level shortcuts, only forwarded to the page when we don't
        // handle them ourselves.
        if event.state == ElementState::Pressed && !event.repeat {
            match &event.logical_key {
                WinitKey::Named(WinitNamedKey::ArrowLeft) if modifiers.alt_key() => {
                    let _ = webview.go_back(1);
                    return;
                }
                WinitKey::Named(WinitNamedKey::ArrowRight) if modifiers.alt_key() => {
                    let _ = webview.go_forward(1);
                    return;
                }
                WinitKey::Named(WinitNamedKey::Home) if modifiers.alt_key() => {
                    webview.load(self.home_url.clone());
                    return;
                }
                WinitKey::Named(WinitNamedKey::F5) => {
                    webview.reload();
                    return;
                }
                WinitKey::Named(WinitNamedKey::BrowserBack) => {
                    let _ = webview.go_back(1);
                    return;
                }
                WinitKey::Named(WinitNamedKey::BrowserForward) => {
                    let _ = webview.go_forward(1);
                    return;
                }
                WinitKey::Named(WinitNamedKey::BrowserRefresh) => {
                    webview.reload();
                    return;
                }
                WinitKey::Named(WinitNamedKey::BrowserHome) => {
                    webview.load(self.home_url.clone());
                    return;
                }
                WinitKey::Character(text) if text.as_str() == "r" && modifiers.control_key() => {
                    webview.reload();
                    return;
                }
                _ => {}
            }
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
            convert_modifiers(modifiers),
            event.repeat,
            false,
        );
        webview.notify_input_event(InputEvent::Keyboard(keyboard_event));
    }
}

impl servo::WebViewDelegate for AppState {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        self.window.set_title(title.as_deref().unwrap_or("cuqui"));
    }

    fn notify_cursor_changed(&self, _: WebView, cursor: Cursor) {
        self.window.set_cursor_visible(cursor != Cursor::None);
        self.window.set_cursor(convert_cursor(cursor));
    }
}

enum App {
    Initial { waker: Waker, url: Url },
    Running(Rc<AppState>),
}

impl App {
    fn new(event_loop: &EventLoop<WakerEvent>, url: Url) -> Self {
        Self::Initial {
            waker: Waker::new(event_loop),
            url,
        }
    }
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Self::Initial { waker, url } = self {
            let waker = waker.clone();
            let url = url.clone();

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

            let app_state = Rc::new(AppState {
                window,
                servo,
                rendering_context,
                webviews: Default::default(),
                home_url: url.clone(),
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
