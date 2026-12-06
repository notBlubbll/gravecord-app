// app-web: gravecord's wasm web client (Spacebar-targeted), milestone 1.
// Own namespace — the desktop `app/` crate is untouched by design.
//
// Flow: the page picks its server (?api= / ?gateway= / ?cdn=, else the saved
// choice, else the pinned Discord endpoints), reads its token from the URL
// fragment, asks the server for the signed-in user, and renders it. The desktop
// transport (`dc-http`, Chromium TLS) is replaced here by `dc-webhttp`.
#![allow(dead_code)]

mod server;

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

/// The signed-in account's display name, once it has been fetched.
#[derive(Debug)]
struct Session {
    /// Which server this page talks to, as the shell shows it.
    server: String,
    /// One line of the status, e.g. "signed in as notBlubbll" or the transport error.
    status: String,
    /// Guild names once loaded; empty until the guilds answer.
    guilds: Vec<String>,
}

impl Session {
    fn loading(server: String) -> Self {
        Self {
            status: format!("connecting to {server}…"),
            server,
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
        for line in std::iter::once(format!("server: {}", self.session.server))
            .chain(std::iter::once(self.session.status.clone()))
            .chain(self.session.guilds.iter().map(|g| format!("guild: {g}")))
        {
            column = column.child(div().child(line));
        }
        column
    }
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
        // Milestone-1 test harness: plain JSON gateway frames (no ETF, no zstd-stream),
        // which a local mock server can speak. The ETF/zstd path is compiled and
        // cfg-covered but needs a Spacebar-shaped server to exercise.
        dc_gateway::set_json_encoding(true);
        let fonts: Vec<Cow<[u8]>> = FONT_ASSETS.iter().map(|f| Cow::Borrowed(*f)).collect();
        cx.text_system()
            .add_fonts(fonts)
            .expect("failed to register embedded fonts");

        // The endpoint switch: URL parameters, else the saved choice, else Discord.
        let server = server::selected_server();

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
                        session: Session::loading(server.label().to_string()),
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
        let api = server.api.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let mut cx = async_cx;
            // Without a token there is no identity to ask for: saying so beats spending a
            // request on `/users/@me`, which the instance answers with a bare 400.
            let Some(token) = server::token() else {
                cx.update_entity(&shell, |this, cx| {
                    this.session.status =
                        "not signed in: paste your account token below".to_owned();
                    cx.notify();
                });
                return;
            };
            let mut client = dc_webhttp::Client::new(api)
                .with_token(dc_proto::secrets::Token::new(token.clone()));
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
                            log(&format!("guilds failed: {error}"));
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

            // Then the gateway: the live connection that carries dispatches into
            // `dc-state` (not carried yet), for now shown as event lines.
            let server_gateway = server.gateway.clone();
            let server_token = server::token();
            let mut async_cx2 = gpui::AsyncApp::clone(&cx);
            if let Some(token) = server_token {
                log(&format!("gateway spawn to {server_gateway}"));
                let config = dc_gateway::Config {
                    token: dc_proto::secrets::Token::new(token),
                    identity: dc_proto::identity::Identity::new(),
                    state: dc_proto::identity::IdentifyState::default(),
                    gateway_url: Some(server_gateway),
                };
                let mut async_cx = async_cx2;
                wasm_bindgen_futures::spawn_local(async move {
                    let mut count = 0u32;
                    let (_commands, mut events) = dc_gateway::spawn(config);
                    while let Some(event) = events.recv().await {
                        count += 1;
                        if count <= 2 {
                            log(&format!("gateway event: {event:?}"));
                        }
                        let line = match event {
                            dc_gateway::Event::Connected => "gateway connected".to_owned(),
                            dc_gateway::Event::Dispatch { name, .. } => {
                                format!("dispatch: {name}")
                            }
                            dc_gateway::Event::Reconnecting { delay } => {
                                format!("gateway reconnecting in {delay:?}")
                            }
                            _ => String::new(),
                            dc_gateway::Event::Closed { code, reason } => {
                                format!("gateway closed: {code} ({reason})")
                            }
                            dc_gateway::Event::AuthenticationFailed => {
                                "gateway: authentication failed".to_owned()
                            }
                        };
                        if line.is_empty() {
                            continue;
                        }
                        async_cx.update_entity(&shell, |this, cx| {
                            this.session.guilds.push(line);
                            cx.notify();
                        });
                    }
                });
            }
        });
    });
}
