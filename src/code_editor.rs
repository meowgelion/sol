// the code editor on the code tab and the scripts page: monaco (vs code's
// editor) in a webview2 child window laid over a placeholder in the slint ui.
// webview2 ships with windows 11. anywhere it isn't available (or if monaco
// can't load) the ui falls back to a plain text box.

use serde::Deserialize;

/// monaco is loaded from a cdn; 0.52 is the last line with the classic
/// loader + worker layout, which works from a page with a null origin
#[cfg_attr(not(windows), allow(dead_code))]
pub const monaco_base: &str = "https://cdn.jsdelivr.net/npm/monaco-editor@0.52.2/min";

/// the page the webview shows
#[cfg_attr(not(windows), allow(dead_code))]
pub fn page_html() -> String {
    let types = serde_json::to_string(include_str!("../templates/sol.d.ts")).unwrap_or_else(|_| "\"\"".into());
    include_str!("../templates/editor.html").replace("__MONACO_BASE__", monaco_base).replace("__SOL_DTS__", &types)
}

/// something the editor page told us
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum event {
    /// the page's script is running; calls can be delivered now
    loaded,
    /// monaco finished loading
    ready,
    /// the text of document `id` changed
    change { id: String, value: String },
    /// ctrl+s inside the editor
    save,
    /// monaco couldn't load (offline, blocked, ...)
    failed { reason: String },
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_event(body: &str) -> Option<event> {
    serde_json::from_str(body).ok()
}

/// colors the editor should use, taken from the app theme
#[derive(Debug, Clone, PartialEq)]
pub struct editor_theme {
    pub dark: bool,
    pub background: String,
    pub accent: String,
    pub line_highlight: String,
}

pub fn hex(color: slint::Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.red(), color.green(), color.blue())
}

/// javascript calls into the page
pub fn open_script(id: &str, language: &str, value: &str) -> String {
    let arg = serde_json::json!({ "id": id, "language": language, "value": value, "read_only": false });
    format!("window.sol_editor && sol_editor.open({arg})")
}

pub fn set_value_script(id: &str, value: &str) -> String {
    let arg = serde_json::json!({ "id": id, "value": value });
    format!("window.sol_editor && sol_editor.set_value({arg})")
}

pub fn theme_script(theme: &editor_theme) -> String {
    let arg = serde_json::json!({
        "dark": theme.dark,
        "background": theme.background,
        "accent": theme.accent,
        "line_highlight": theme.line_highlight,
    });
    format!("window.sol_editor && sol_editor.set_theme({arg})")
}

#[cfg(windows)]
pub use windows_host::*;

#[cfg(not(windows))]
pub use no_host::*;

/// no webview on this platform: the ui uses its built-in text box
#[cfg(not(windows))]
mod no_host {
    use crate::app_window;

    pub fn available() -> bool {
        false
    }
    pub fn start(_ui: &app_window, _on_event: impl Fn(super::event) + 'static) {}
    pub fn set_bounds(_x: f32, _y: f32, _width: f32, _height: f32) {}
    pub fn set_visible(_visible: bool) {}
    pub fn run(_script: String) {}
}

#[cfg(windows)]
mod windows_host {
    use super::event;
    use crate::app_window;
    use slint::ComponentHandle;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct host {
        webview: wry::WebView,
        /// scripts waiting for the page to start
        queue: Vec<String>,
        loaded: bool,
        visible: bool,
        bounds: (f32, f32, f32, f32),
    }

    type event_handler = Rc<dyn Fn(event)>;

    thread_local! {
        static host_slot: RefCell<Option<host>> = const { RefCell::new(None) };
        static handler: RefCell<Option<event_handler>> = const { RefCell::new(None) };
    }

    pub fn available() -> bool {
        true
    }

    fn rect(bounds: (f32, f32, f32, f32)) -> wry::Rect {
        let (x, y, width, height) = bounds;
        wry::Rect {
            position: wry::dpi::LogicalPosition::new(x as f64, y as f64).into(),
            size: wry::dpi::LogicalSize::new(width.max(1.0) as f64, height.max(1.0) as f64).into(),
        }
    }

    /// create the (hidden) webview. call once the window is showing
    pub fn start(ui: &app_window, on_event: impl Fn(event) + 'static) {
        if host_slot.with(|slot| slot.borrow().is_some()) {
            return;
        }
        handler.with(|h| *h.borrow_mut() = Some(Rc::new(on_event)));

        let window_handle = ui.window().window_handle();
        let built = wry::WebViewBuilder::new()
            .with_html(super::page_html())
            .with_visible(false)
            .with_bounds(rect((0.0, 0.0, 1.0, 1.0)))
            .with_background_color((30, 30, 30, 255))
            .with_ipc_handler(move |request: wry::http::Request<String>| {
                let body = request.into_body();
                // handle it after this callback returns, never inside webview2's call
                let _ = slint::invoke_from_event_loop(move || deliver(&body));
            })
            .build_as_child(&window_handle);

        match built {
            Ok(webview) => host_slot.with(|slot| {
                *slot.borrow_mut() =
                    Some(host { webview, queue: Vec::new(), loaded: false, visible: false, bounds: (0.0, 0.0, 1.0, 1.0) })
            }),
            Err(error) => deliver_event(event::failed { reason: format!("webview2 isn't available: {error}") }),
        }

        // clicking anywhere in the slint ui gives keyboard focus back to it
        // (clicks on the editor go to the webview, so they never land here)
        use slint::winit_030::WinitWindowAccessor;
        ui.window().on_winit_window_event(|_window, window_event| {
            if let slint::winit_030::winit::event::WindowEvent::MouseInput {
                state: slint::winit_030::winit::event::ElementState::Pressed,
                ..
            } = window_event
            {
                host_slot.with(|slot| {
                    if let Some(host) = slot.borrow().as_ref() {
                        let _ = host.webview.focus_parent();
                    }
                });
            }
            slint::winit_030::EventResult::Propagate
        });
    }

    fn deliver(body: &str) {
        let Some(parsed) = super::parse_event(body) else { return };
        if parsed == event::loaded {
            // the page is listening: send everything that was waiting
            let queued = host_slot.with(|slot| {
                let mut slot = slot.borrow_mut();
                let host = slot.as_mut()?;
                host.loaded = true;
                Some(std::mem::take(&mut host.queue))
            });
            for script in queued.unwrap_or_default() {
                run(script);
            }
            return;
        }
        deliver_event(parsed);
    }

    fn deliver_event(parsed: event) {
        if let Some(callback) = handler.with(|h| h.borrow().clone()) {
            callback(parsed);
        }
    }

    pub fn set_bounds(x: f32, y: f32, width: f32, height: f32) {
        host_slot.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut()
                && host.bounds != (x, y, width, height)
            {
                host.bounds = (x, y, width, height);
                let _ = host.webview.set_bounds(rect(host.bounds));
            }
        });
    }

    pub fn set_visible(visible: bool) {
        host_slot.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut()
                && host.visible != visible
            {
                host.visible = visible;
                let _ = host.webview.set_visible(visible);
                if !visible {
                    let _ = host.webview.focus_parent();
                }
            }
        });
    }

    /// run javascript in the page (queued until it has loaded)
    pub fn run(script: String) {
        host_slot.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut() {
                if host.loaded {
                    let _ = host.webview.evaluate_script(&script);
                } else {
                    host.queue.push(script);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_has_everything_filled_in() {
        let html = page_html();
        assert!(!html.contains("__MONACO_BASE__"));
        assert!(!html.contains("__SOL_DTS__"));
        assert!(html.contains("declare module \\\"sol\\\""));
    }

    #[test]
    fn parses_page_messages() {
        assert_eq!(parse_event(r#"{"type":"ready"}"#), Some(event::ready));
        assert_eq!(
            parse_event(r#"{"type":"change","id":"script","value":"x"}"#),
            Some(event::change { id: "script".into(), value: "x".into() })
        );
        assert_eq!(parse_event(r#"{"type":"failed","reason":"offline"}"#), Some(event::failed { reason: "offline".into() }));
        assert_eq!(parse_event("nonsense"), None);
    }

    #[test]
    fn scripts_are_valid_json_calls() {
        let script = open_script("command", "typescript", "const a = \"</script>\";\n");
        assert!(script.starts_with("window.sol_editor && sol_editor.open({"));
        assert!(script.contains("\\\"</script>\\\""));
    }
}
