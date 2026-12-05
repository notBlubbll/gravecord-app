//! The browser fetch transport for the wasm web client: the same REST routes as `dc-http`, sent
//! through the page's `fetch` and `WebSocket` instead of a pinned Chromium client.
//!
//! Milestone 1 is GET/POST/request with JSON in and out and the 429 retry of `dc-http`; milestone
//! 2 adds the upload surface (the `FormData`, `Blob` and `File` features are already enabled).
//! The headers are the browser half of the pinned set: `Authorization`, `X-Super-Properties` from
//! `dc-proto`'s `Identity`, and the locale and timezone of the page. `User-Agent` is set for
//! parity with the pinned client, but a browser refuses to carry it on `fetch` (a forbidden
//! header name), so the platform's own goes out instead.
//!
//! The crate exists only where a browser is: everywhere else it is empty, so the desktop workspace
//! builds it as a no-op.

#![cfg(target_arch = "wasm32")]

use dc_proto::pin;
use dc_proto::secrets::Token;
use futures_util::Stream;
use gloo_net::http::{Method, RequestBuilder};
use serde_json::Value;
use std::pin::Pin;
use std::task::{Context, Poll};
use tracing::{debug, warn};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// The most a route is sent after a 429 before the caller gets the wait instead (dc-http's bound).
const MAX_RATE_LIMIT_RETRIES: u32 = 5;

/// What a request on the browser transport can fail with: one enum for the whole crate, with the
/// shapes of `dc-http`'s `Error` (transport, status, rate limit) plus the two the browser adds.
#[derive(Debug)]
pub enum Error {
    /// The fetch itself failed: no network, a CORS refusal, an address that does not answer.
    Transport(gloo_net::Error),
    /// The route answered outside 2xx. `path` is the route's path without its query, as a debug
    /// log shows it; `body` is the answer's JSON, or null when it was not JSON.
    Status {
        path: String,
        status: u16,
        body: Value,
    },
    /// Every attempt was answered 429. `retry_after` is what the last answer asked to wait, in
    /// seconds as the body carries it, so a caller can hold off as the official client does.
    RateLimited {
        path: String,
        retry_after: Option<f64>,
    },
    /// The method is not one the transport sends.
    UnsupportedMethod(String),
    /// A WebSocket call failed: an address that is not a ws:// one, or a send on a socket that
    /// cannot send.
    WebSocket(String),
}

impl From<gloo_net::Error> for Error {
    fn from(error: gloo_net::Error) -> Self {
        Error::Transport(error)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Transport(error) => write!(f, "request failed: {error}"),
            Error::Status { path, status, .. } => write!(f, "{path} returned {status}"),
            Error::RateLimited { path, .. } => write!(f, "{path} stayed rate limited"),
            Error::UnsupportedMethod(method) => write!(f, "unsupported method {method}"),
            Error::WebSocket(message) => write!(f, "websocket failed: {message}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Transport(error) => Some(error),
            _ => None,
        }
    }
}

/// The page's identity, made once: super properties name this run's launch ids, so every request
/// of the page carries the same ones, as the official client's one page does. On wasm
/// `Identity::new` reports "en-US" for the locale and "UTC" for the timezone (dc-proto's own
/// fallbacks, until dc-proto reads the browser's locale on wasm).
fn identity() -> &'static dc_proto::identity::Identity {
    static IDENTITY: std::sync::OnceLock<dc_proto::identity::Identity> = std::sync::OnceLock::new();
    IDENTITY.get_or_init(dc_proto::identity::Identity::new)
}

/// A route as the debug log writes it: the path only. Queries can carry what the user typed (a
/// search) or a refresh token, and logs leave the machine in bug reports (dc-http's rule).
fn log_path(route: &str) -> &str {
    route.split_once('?').map_or(route, |(path, _)| path)
}

/// The HTTP method of a request, from the name a caller writes. Only the methods the transport
/// sends; anything else is refused rather than passed to `fetch` as an extension method.
fn parse_method(method: &str) -> Option<Method> {
    match method.to_ascii_uppercase().as_str() {
        "GET" => Some(Method::GET),
        "POST" => Some(Method::POST),
        "PUT" => Some(Method::PUT),
        "DELETE" => Some(Method::DELETE),
        "PATCH" => Some(Method::PATCH),
        "HEAD" => Some(Method::HEAD),
        _ => None,
    }
}

/// Whether a request spends money or changes a paid plan: a purchase (`POST /store/skus/{sku}/purchase`),
/// a subscription made, changed or paid (`/users/@me/billing/subscriptions` and below, previews left out),
/// a billing order, a gift card redeemed, Boosts applied. Such a request is sent once: a second copy
/// could charge twice (dc-http's rule).
fn spends_money(method: &Method, route: &str) -> bool {
    if *method == Method::GET {
        return false;
    }
    let path = route.split('?').next().unwrap_or(route);
    if path.ends_with("/preview") {
        return false;
    }
    (path.starts_with("/store/skus/") && path.ends_with("/purchase"))
        || path.starts_with("/users/@me/billing/subscriptions")
        || path.starts_with("/billing/")
        || path.starts_with("/users/@me/billing/invoices")
        || (path.starts_with("/guilds/") && path.ends_with("/premium/subscriptions"))
}

fn single_shot(method: &Method, route: &str) -> bool {
    if spends_money(method, route) {
        return true;
    }
    if *method == Method::GET {
        return false;
    }
    let path = route.split('?').next().unwrap_or(route);
    path.starts_with("/quests/") && (path.ends_with("/claim-reward") || path.ends_with("/enroll"))
}

// Module 138399 handles a slowmode rejection in the composer; retrying it here would send the held
// message later (dc-http's rule, code 20016).
fn slowmode_rejection(body: &Value) -> bool {
    body["code"].as_u64() == Some(20016)
}

/// How long to wait before the next attempt. A 429 that names `retry_after` is waited out as
/// dc-http waits it out (bounded at a minute); one that names no wait backs off exponentially
/// (1 s, 2 s, 4 s, …, capped at 30 s) where dc-http waits its flat second.
fn retry_wait(body: &Value, attempt: u32) -> std::time::Duration {
    match body["retry_after"].as_f64() {
        Some(seconds) => std::time::Duration::from_secs_f64(seconds.clamp(0.0, 60.0)),
        None => std::time::Duration::from_secs(2u64.pow(attempt).min(30)),
    }
}

/// The text of a failed JS call, for [`Error::WebSocket`]: the value itself when it is a string.
fn js_text(value: &wasm_bindgen::JsValue) -> String {
    value.as_string().unwrap_or_else(|| "a JavaScript error".to_owned())
}

/// The browser transport's client: where routes go and the account's token, nothing else. The
/// pinned client of `dc-http` carries connection pools and an identity to manage; the page has
/// the browser's own connection pool and one identity for the run.
pub struct Client {
    /// Where routes are sent: a self-hosted server's address (`https://host/api/v9`), or
    /// [`pin::API_BASE`] for Discord itself. A test points it at a local server, as dc-http's does.
    api_base: String,
    /// The account's token, sent as `Authorization` once set; absent for the logged-out routes
    /// (`/auth/login` and the experiments come before the login).
    token: Option<Token>,
}

impl Client {
    /// A client for `api_base` with no token yet.
    pub fn new(api_base: impl Into<String>) -> Self {
        Self {
            api_base: api_base.into(),
            token: None,
        }
    }

    /// Every request after this one carries the token as `Authorization`: the login hands it
    /// over, and a renewed token replaces it (dc-http's `set_token`, at construction).
    pub fn with_token(mut self, token: Token) -> Self {
        self.token = Some(token);
        self
    }

    pub async fn get(&self, path: &str) -> Result<Value, Error> {
        self.request("GET", path, None).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Result<Value, Error> {
        self.request("POST", path, Some(body)).await
    }

    /// One API request: the method, the route under [`Client::api_base`], and an optional JSON
    /// body. The answer is its JSON, or null when the body was empty; a status outside 2xx is
    /// [`Error::Status`]. A 429 is waited out and the request sent again, as `dc-http` does, up
    /// to [`MAX_RATE_LIMIT_RETRIES`] times; a purchase or quest claim is never sent twice.
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, Error> {
        let parsed =
            parse_method(method).ok_or_else(|| Error::UnsupportedMethod(method.to_owned()))?;
        let url = format!("{}{}", self.api_base.trim_end_matches('/'), path);
        let mut last_retry_after = None;
        for attempt in 0..=MAX_RATE_LIMIT_RETRIES {
            let super_properties = identity().super_properties_header(true);
            let mut builder = RequestBuilder::new(&url)
                .header("accept", "*/*")
                // The pinned client's super properties, from this run's identity.
                .header("x-super-properties", super_properties.as_str())
                .header("x-discord-locale", &identity().system.locale)
                .header("x-discord-timezone", &identity().system.timezone)
                // A browser refuses to set User-Agent on fetch (a forbidden header name); it is
                // set here for parity with the pinned client and any non-browser transport.
                .header("user-agent", pin::USER_AGENT);
            if let Some(token) = &self.token {
                builder = builder.header("authorization", token.expose());
            }
            let builder = builder.method(parsed.clone());
            let response = match body {
                Some(body) => builder.json(body)?.send().await?,
                None => builder.send().await?,
            };
            let status = response.status();
            debug!("{method} {}: {status}", log_path(path));
            if status == 429 {
                let body: Value = response.json().await.unwrap_or(Value::Null);
                if single_shot(&parsed, path) {
                    // A purchase or a quest claim is never sent a second time.
                    return Err(Error::RateLimited {
                        path: log_path(path).to_owned(),
                        retry_after: body["retry_after"].as_f64(),
                    });
                }
                if slowmode_rejection(&body) {
                    return Err(Error::Status {
                        path: log_path(path).to_owned(),
                        status,
                        body,
                    });
                }
                last_retry_after = body["retry_after"].as_f64();
                let wait = retry_wait(&body, attempt);
                warn!(
                    "{method} {} rate limited for {wait:?}, attempt {attempt}",
                    log_path(path)
                );
                if attempt == MAX_RATE_LIMIT_RETRIES {
                    // No attempt follows; the caller gets the wait instead.
                    break;
                }
                gloo_timers::future::TimeoutFuture::new(
                    u32::try_from(wait.as_millis()).unwrap_or(u32::MAX),
                )
                .await;
                continue;
            }
            let text = response.text().await?;
            let value = if text.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(&text).unwrap_or(Value::Null)
            };
            if (200..300).contains(&status) {
                return Ok(value);
            }
            return Err(Error::Status {
                path: log_path(path).to_owned(),
                status,
                body: value,
            });
        }
        Err(Error::RateLimited {
            path: log_path(path).to_owned(),
            retry_after: last_retry_after,
        })
    }

    /// The gateway socket: a [`MessageStream`] over a `web_sys::WebSocket` to `base` + `path`
    /// (the gateway's address is [`pin::GATEWAY_ENDPOINT`] for Discord, a self-hosted server's
    /// own `wss://` address otherwise). The token is not a header here: the gateway authenticates
    /// in its IDENTIFY payload, which the caller builds with `dc-proto`.
    pub fn websocket(&self, base: &str, path: &str) -> Result<MessageStream, Error> {
        let url = format!("{}{}", base.trim_end_matches('/'), path);
        let ws = web_sys::WebSocket::new_with_str(&url, "")
            .map_err(|value| Error::WebSocket(js_text(&value)))?;
        let (tx, frames) = async_channel::unbounded();
        let tx = std::rc::Rc::new(tx);
        // The events arrive through an unbounded channel the closures push into with `try_send`:
        // an unbounded channel never fills, so the push never blocks (wasm has no thread to
        // block), and a closed channel only means the stream is gone.
        let onmessage_tx = std::rc::Rc::clone(&tx);
        let onmessage = Closure::wrap(Box::new(move |event: web_sys::MessageEvent| {
            // Gateway frames are JSON text; a binary frame (the gateway sends none) is dropped.
            if let Some(text) = event.data().as_string() {
                let _ = onmessage_tx.try_send(WsMessage::Text(text));
            }
        }) as Box<dyn FnMut(web_sys::MessageEvent)>);
        ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        let onclose_tx = std::rc::Rc::clone(&tx);
        let onclose = Closure::wrap(Box::new(move |event: web_sys::CloseEvent| {
            // 1006 is the browser's code for a connection that died without a close frame.
            let message = if event.code() == 1006 {
                WsMessage::Failed("the connection closed without a close frame".to_owned())
            } else {
                WsMessage::Closed {
                    code: event.code(),
                    reason: event.reason(),
                }
            };
            let _ = onclose_tx.try_send(message);
        }) as Box<dyn FnMut(web_sys::CloseEvent)>);
        ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
        // Dropping a `Closure` invalidates the JS function it wraps, so the stream holds the
        // closures for as long as the socket lives; dropping the stream ends them too.
        Ok(MessageStream {
            ws,
            frames: Box::pin(frames),
            onmessage,
            onclose,
        })
    }
}

/// What a [`MessageStream`] yields: the frames as they arrive, then how the socket ended.
#[derive(Debug)]
pub enum WsMessage {
    /// One text frame (the gateway speaks JSON text).
    Text(String),
    /// The socket closed with a close frame.
    Closed { code: u16, reason: String },
    /// The connection failed or died: close code 1006, no close frame.
    Failed(String),
}

/// A gateway socket as a `futures_util::Stream` of [`WsMessage`] plus its sink half: [`send`] for
/// one text frame and [`close`] for the socket. This is the minimal MessageStream adapter the
/// gateway client reads from; milestone 1 keeps it to text frames.
pub struct MessageStream {
    ws: web_sys::WebSocket,
    // Pinned: `async_channel::Receiver` is not `Unpin`, and the stream is polled through it.
    frames: Pin<Box<async_channel::Receiver<WsMessage>>>,
    onmessage: Closure<dyn FnMut(web_sys::MessageEvent)>,
    onclose: Closure<dyn FnMut(web_sys::CloseEvent)>,
}

impl MessageStream {
    /// The sink half: one text frame. Sending on a socket that cannot send is an error, as
    /// `WebSocket.send` is in the browser.
    pub async fn send(&self, text: &str) -> Result<(), Error> {
        self.ws
            .send_with_str(text)
            .map_err(|value| Error::WebSocket(js_text(&value)))
    }

    /// Closes the socket; the stream then ends with the `Closed` (or `Failed`) the browser
    /// reports for the close.
    pub fn close(&self) {
        let _ = self.ws.close();
    }
}

impl Stream for MessageStream {
    type Item = WsMessage;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // Every field is Unpin (the web-sys types, the closures and the channel receiver are all
        // plain JsValue wrappers), so the receiver can be pinned from a plain reborrow.
        Stream::poll_next(self.frames.as_mut(), cx)
    }
}
