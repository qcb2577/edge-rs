use std::cell::Cell;
use std::rc::Rc;

use euclid::Scale;
use servo::{
    Code, DeviceIndependentPixel, DevicePixel, DevicePoint, EventLoopWaker, InputEvent, Key,
    KeyState, KeyboardEvent, Location, Modifiers, MouseButton as ServoMouseButton,
    MouseButtonAction, MouseButtonEvent, MouseMoveEvent, NamedKey as ServoNamedKey,
    RenderingContext, Servo,
    ServoBuilder, WebView, WebViewBuilder, WebViewPoint, WheelDelta, WheelEvent, WheelMode,
    WindowRenderingContext,
};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::keyboard::{Key as TaoKey, KeyCode, KeyLocation};
use tao::window::{Window, WindowBuilder};

pub struct ServoWaker(pub EventLoopProxy<crate::UserEvent>);

impl EventLoopWaker for ServoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(ServoWaker(self.0.clone()))
    }

    fn wake(&self) {
        let _ = self.0.send_event(crate::UserEvent::ServoWake);
    }
}

pub struct ServoWindow {
    pub window: Window,
    pub webview: WebView,
    pub url: String,
    cursor: Cell<PhysicalPosition<f64>>,
    rendering_context: Rc<WindowRenderingContext>,
}

impl ServoWindow {
    pub fn new(
        elwt: &EventLoopWindowTarget<crate::UserEvent>,
        servo: &Servo,
        url: &str,
    ) -> Result<Self, String> {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

        let window = WindowBuilder::new()
            .with_title("Servo · Edge-Rust")
            .with_inner_size(LogicalSize::new(1200.0, 840.0))
            .build(elwt)
            .map_err(|e| e.to_string())?;

        let size = window.inner_size();
        let display_handle = window
            .display_handle()
            .map_err(|e| format!("display handle: {e}"))?;
        let window_handle = window
            .window_handle()
            .map_err(|e| format!("window handle: {e}"))?;
        let rendering_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, size)
                .map_err(|e| format!("rendering context: {e:?}"))?,
        );
        let _ = rendering_context.make_current();

        let parsed = url::Url::parse(url)
            .or_else(|_| {
                url::Url::parse(&format!(
                    "https://www.bing.com/search?q={}",
                    url.replace(' ', "+")
                ))
            })
            .map_err(|e| e.to_string())?;

        let webview = WebViewBuilder::new(servo, rendering_context.clone())
            .hidpi_scale_factor(Scale::<f32, DeviceIndependentPixel, DevicePixel>::new(window.scale_factor() as f32))
            .url(parsed)
            .build();

        webview.resize(size);
        webview.show();

        Ok(Self {
            window,
            webview,
            url: url.to_string(),
            cursor: Cell::new(PhysicalPosition::new(0.0, 0.0)),
            rendering_context,
        })
    }

    pub fn pump(&self, servo: &Servo) {
        servo.spin_event_loop();
        if self.webview.animating() {
            self.window.request_redraw();
        }
        let _ = self.rendering_context.make_current();
        self.webview.paint();
        self.rendering_context.present();
    }

    pub fn load(&self, url: &str) {
        if let Ok(parsed) = url::Url::parse(url) {
            self.webview.load(parsed);
        }
    }

    pub fn sync_title(&self) {
        if let Some(t) = self.webview.page_title() {
            if !t.is_empty() {
                self.window.set_title(&format!("{t} — Servo"));
            }
        }
    }

    fn point(&self, x: f64, y: f64) -> WebViewPoint {
        WebViewPoint::Device(DevicePoint::new(x as f32, y as f32))
    }

    pub fn handle_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Resized(size) => {
                self.webview.resize(*size);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor.set(*position);
                let p = self.point(position.x, position.y);
                self.webview
                    .notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(p)));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pos = self.cursor.get();
                let action = match state {
                    ElementState::Pressed => MouseButtonAction::Down,
                    ElementState::Released => MouseButtonAction::Up,
                    _ => MouseButtonAction::Down,
                };
                let button = match button {
                    MouseButton::Left => ServoMouseButton::Primary,
                    MouseButton::Right => ServoMouseButton::Secondary,
                    MouseButton::Middle => ServoMouseButton::Auxiliary,
                    MouseButton::Other(n) => ServoMouseButton::Other(*n),
                    _ => ServoMouseButton::Primary,
                };
                self.webview
                    .notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                        action,
                        button,
                        self.point(pos.x, pos.y),
                    )));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let pos = self.cursor.get();
                let (x, y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (*x as f64 * 40.0, *y as f64 * 40.0),
                    MouseScrollDelta::PixelDelta(p) => (p.x, p.y),
                    _ => (0.0, 0.0),
                };
                let wheel = WheelEvent::new(
                    WheelDelta {
                        x,
                        y,
                        z: 0.0,
                        mode: WheelMode::DeltaPixel,
                    },
                    self.point(pos.x, pos.y),
                    Modifiers::empty(),
                );
                self.webview.notify_input_event(InputEvent::Wheel(wheel));
            }
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                let state = match key_event.state {
                    ElementState::Pressed => KeyState::Down,
                    ElementState::Released => KeyState::Up,
                    _ => KeyState::Down,
                };
                let key = tao_key(&key_event.logical_key);
                let code = tao_code(&key_event.physical_key);
                let location = match key_event.location {
                    KeyLocation::Standard => Location::Standard,
                    KeyLocation::Left => Location::Left,
                    KeyLocation::Right => Location::Right,
                    KeyLocation::Numpad => Location::Numpad,
                    _ => Location::Standard,
                };
                let mut modifiers = Modifiers::empty();
                if key_event.location == KeyLocation::Numpad {
                    modifiers |= Modifiers::NUM_LOCK;
                }
                let ke = KeyboardEvent::new_without_event(
                    state,
                    key,
                    code,
                    location,
                    modifiers,
                    key_event.repeat,
                    false,
                );
                self.webview
                    .notify_input_event(InputEvent::Keyboard(ke));
            }
            _ => {}
        }
    }
}

fn serde_roundtrip<T: serde::Serialize, U: serde::de::DeserializeOwned>(value: &T) -> Option<U> {
    let json = serde_json::to_string(value).ok()?;
    serde_json::from_str(&json).ok()
}

fn tao_key(key: &TaoKey) -> Key {
    match key {
        TaoKey::Character(c) => Key::Character(c.to_string()),
        other => {
            let name = format!("{other:?}");
            match serde_json::from_str::<ServoNamedKey>(&format!("\"{name}\"")) {
                Ok(n) => Key::Named(n),
                Err(_) => Key::Named(ServoNamedKey::Unidentified),
            }
        }
    }
}

fn tao_code(code: &KeyCode) -> Code {
    let mut converted: Option<Code> = serde_roundtrip(&format!("{code:?}"));
    if converted.is_none() {
        let name = format!("{code:?}");
        let mapped = match name.as_str() {
            "Enter" => "Enter",
            "Tab" => "Tab",
            "Space" => "Space",
            "Backspace" => "Backspace",
            "Escape" => "Escape",
            "ArrowUp" => "ArrowUp",
            "ArrowDown" => "ArrowDown",
            "ArrowLeft" => "ArrowLeft",
            "ArrowRight" => "ArrowRight",
            "ShiftLeft" => "ShiftLeft",
            "ShiftRight" => "ShiftRight",
            "ControlLeft" => "ControlLeft",
            "ControlRight" => "ControlRight",
            "AltLeft" => "AltLeft",
            "AltRight" => "AltRight",
            _ => "Unidentified",
        };
        converted = serde_json::from_str::<Code>(&format!("\"{mapped}\"")).ok();
    }
    converted.unwrap_or(Code::Unidentified)
}
