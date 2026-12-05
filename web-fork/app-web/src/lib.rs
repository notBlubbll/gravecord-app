// app-web: gravecord's wasm web client (Spacebar-targeted), milestone 1.
// Own namespace — the desktop `app/` crate is untouched by design.
//
// Flow: the page reads its server address and token from the URL (`?api=…`, `#t=…`),
// asks the server for the signed-in user, and renders it. The desktop transport
// (`dc-http`, Chromium TLS) is replaced here by `dc-webhttp` (browser fetch).
#![allow(dead_code)]

use gpui::{
    div, prelude::*, rgb, App, Application, Context, Entity, Font, Render, Window, WindowOptions,
};
use std::borrow::Cow;
use wasm_bindgen::prelude::*;

const FONT_ASSETS: &[&[u8]] = &[
    include_bytes!("../fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf"),
    include_bytes!("../fonts/ibm-plex-sans/IBMPlexSans-Italic.ttf"),
    include_bytes!("../fonts/ibm-plex-sans/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../fonts/ibm-plex-sans/IBMPlexSans-SemiBoldItalic.ttf"),
    include_bytes!("../fonts/lilex/Lilex-Regular.ttf"),
    include_bytes!("../fonts/lilex/Lilex-Bold.ttf"),
    include_bytes!("../fonts/lilex/Lilex-Italic.ttf"),
    include_bytes!("../fonts/lilex/Lilex-BoldItalic.ttf"),
];

/// Where routes go when the page does not say (`?api=`).
const DEFAULT_API: &str = "http://127.0.0.1:8082/api/v9";

/// The signed-in account's display name, once it has been fetched.
#[derive(Debug)]
struct Session {
    /// One line of the status, e.g. "signed in as notBlubbll" or the transport error.
    status: String,
    /// Guild names once loaded; empty until the guilds answer.
    guilds: Vec<String>,
}

impl Session {
    fn loading(api: String) -> Self {
        Self {
            status: format!("connecting to {api}…"),
            guilds: Vec::new(),
        }
    }
}

struct Shell {
    session: Session,
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // No system fonts on wasm: pin the tree to an embedded family (registered in `run`).
        let font = Font {
            family: "IBM Plex Sans".into(),
            ..Default::default()
        };
        let mut column = div()
            .font(font)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .size_full()
            .gap_4()
            .bg(rgb(0x1e1e2e))
            .text_color(rgb(0xcdd6f4));
        for line in std::iter::once(self.session.status.clone())
            .chain(self.session.guilds.iter().map(|g| format!("guild: {g}")).collect::<Vec<_>>())
        {
            column = column.child(div().child(line));
        }
        column
    }
}

/// One query parameter of the page's URL (`?api=…`), if present.
fn url_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let search = web_sys::UrlSearchParams::new_with_str(&window.location().search().ok()?).ok()?;
    search.get(name)
}

/// The token from the URL fragment (`#t=…`): fragments are never sent to the server, so a
/// pasted link does not leak the token into an access log.
fn token_from_fragment() -> Option<String> {
    let window = web_sys::window()?;
    let hash = window.location().hash().ok()?;
    let stripped = hash.strip_prefix('#')?;
    let search = web_sys::UrlSearchParams::new_with_str(&stripped).ok()?;
    search.get("t")
}

/// Console log for the transport's own diagnostics (milestone-1 debugging aid).
fn log(message: &str) {
    web_sys::console::log_1(&format!("[app-web] {message}").into());
}

#[wasm_bindgen]
pub fn run() {
    gpui_platform::web_init();

    #[cfg(feature = "multithreaded")]
    let app: Application =
        gpui_platform::application_with_web_backend(gpui_platform::WebBackendPreference::Auto);

    #[cfg(not(feature = "multithreaded"))]
    let app: Application = gpui_platform::single_threaded_web();

    app.run(|cx: &mut App| {
        let fonts: Vec<Cow<[u8]>> = FONT_ASSETS.iter().map(|f| Cow::Borrowed(*f)).collect();
        cx.text_system()
            .add_fonts(fonts)
            .expect("failed to register embedded fonts");

        let api = url_param("api").unwrap_or_else(|| DEFAULT_API.to_owned());

        // The window's root view is the entity the fetch updates, so capture it as it is created.
        let mut root: Option<Entity<Shell>> = None;
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: None,
                    ..Default::default()
                },
                |_, cx| {
                    let shell = cx.new(|_| Shell {
                        session: Session::loading(api.clone()),
                    });
                    root = Some(shell.clone());
                    shell
                },
            )
            .unwrap();
        let _ = window;
        let shell = root.expect("window built its root view");

        // Ask the server who we are, then what we can see, as the official client does at login.
        // `App::spawn`'s future is not pumped on this wasm platform, so drive the task from the
        // JS microtask queue instead, holding an owned `AsyncApp` across the awaits.
        let async_cx = cx.to_async();
        wasm_bindgen_futures::spawn_local(async move {
            let mut cx = async_cx;
            let mut client = dc_webhttp::Client::new(api.clone());
            if let Some(token) = token_from_fragment() {
                client = client.with_token(dc_proto::secrets::Token::new(token));
            }
            let (status, guilds) = match client.get("/users/@me").await {
                Ok(me) => {
                    let name = me["username"].as_str().unwrap_or("unknown").to_owned();
                    let guilds = match client.get("/users/@me/guilds").await {
                        Ok(list) => list
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|g| g["name"].as_str().map(str::to_owned))
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default(),
                        Err(error) => {
                            vec![format!("guilds failed: {error}")]
                        }
                    };
                    (format!("signed in as {name}"), guilds)
                }
                Err(error) => {
                    log(&format!("login failed: {error}"));
                    (format!("login failed: {error}"), Vec::new())
                }
            };
            cx.update_entity(&shell, |this, cx| {
                this.session.status = status;
                this.session.guilds = guilds;
                cx.notify();
            });
        });
    });
}
