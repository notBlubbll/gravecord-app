//! Which server this page talks to: the public Spacebar instance by default,
//! Discord when the page (or a saved choice) says so.
//!
//! One switch drives everything: the REST base of `dc-webhttp`, the gateway base
//! handed to `dc-gateway`, and the CDN host assets are fetched from. Resolution
//! order is URL parameters first (a shareable link carries the server), then the
//! choice saved in `localStorage`, then Discord itself.

use gpui::SharedString;

/// The pinned Discord endpoints, as `dc-proto` carries them.
const DISCORD_API: &str = "https://discordapp.com/api/v9";
/// The public Spacebar instance (spacebar.chat's own `rory` server):
/// the fork's default target, live and CORS-open.
const SPACEBAR_API: &str = "https://api.rory.server.spacebar.chat/api/v9";
const SPACEBAR_GATEWAY: &str = "wss://gateway.rory.server.spacebar.chat:443";
const SPACEBAR_CDN: &str = "cdn.rory.server.spacebar.chat";
const DISCORD_GATEWAY: &str = "wss://gateway.discord.gg";
const DISCORD_CDN: &str = "cdn.discordapp.com";

/// The three endpoints a client needs, as whole origins (`https://host/…`) rather
/// than route paths, so a server swap is a string swap.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub api: String,
    pub gateway: String,
    pub cdn: String,
}

impl Server {
    /// The pinned Discord endpoints.
    /// The public Spacebar instance this fork targets: spacebar.chat's own
    /// `rory` server. The gateway and CDN come from its API response.
    pub fn spacebar() -> Self {
        Self {
            api: SPACEBAR_API.to_owned(),
            gateway: SPACEBAR_GATEWAY.to_owned(),
            cdn: SPACEBAR_CDN.to_owned(),
        }
    }

    /// The pinned Discord endpoints, as `dc-proto` carries them.
    pub fn discord() -> Self {
        Self {
            api: DISCORD_API.to_owned(),
            gateway: DISCORD_GATEWAY.to_owned(),
            cdn: DISCORD_CDN.to_owned(),
        }
    }

    /// A self-hosted server from its API base; the gateway and CDN are derived
    /// from the same host when the page does not give them separately.
    pub fn from_api(api: String) -> Self {
        let origin = origin_of(&api).unwrap_or_else(|| api.clone());
        Self {
            api,
            gateway: scheme_of(&origin).map_or_else(|| "wss://".to_owned() + &origin, |scheme| format!("{scheme}://{origin}")),
            cdn: origin,
        }
    }

    /// Whether this is the pinned Discord server.
    pub fn is_discord(&self) -> bool {
        self.api == DISCORD_API
    }

    /// A label for the shell: the server's host, or "Discord".
    pub fn label(&self) -> SharedString {
        if self.is_discord() {
            return "Discord".into();
        }
        origin_of(&self.api).unwrap_or_else(|| self.api.clone()).into()
    }

    /// Reads the saved choice: a JSON-ish `{"api":…}` under this key, or nothing.
    fn from_storage() -> Option<Self> {
        let storage = web_sys::window()?.local_storage().ok()??;
        let saved = storage.get_item("gravecord.server").ok()??;
        let api = saved.split('"').find(|part| part.starts_with("http"))?.to_owned();
        Some(Self::from_api(api))
    }

    /// Saves the choice so the next visit keeps the same server.
    pub fn save(&self) {
        if let Some(storage) =
            web_sys::window().and_then(|w| w.local_storage().ok().flatten())
        {
            let value = format!("{{\"api\":\"{}\"}}", self.api);
            let _ = storage.set_item("gravecord.server", &value);
        }
    }
}

/// Which server the page talks to: URL parameters first (a shareable link carries
/// the server), then the saved choice, then Discord.
pub fn selected_server() -> Server {
    let params = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok());
    let api = params.as_ref().and_then(|p| p.get("api"));
    let gateway = params.as_ref().and_then(|p| p.get("gateway"));
    let cdn = params.as_ref().and_then(|p| p.get("cdn"));
    if api.is_some() || gateway.is_some() || cdn.is_some() {
        let from_link = api.clone();
        let mut server = from_link
            .map(Server::from_api)
            .or_else(Server::from_storage)
            .unwrap_or_else(Server::spacebar);
        if let Some(gateway) = gateway {
            server.gateway = gateway;
        }
        if let Some(cdn) = cdn {
            server.cdn = cdn;
        }
        if api.is_some() {
            server.save();
        }
        return server;
    }
    Server::from_storage().unwrap_or_else(Server::spacebar)
}

/// The key the page stores a signed-in token under, written by the sign-in box in
/// `index.html` (and readable from the console). Kept out of the URL, which browsers
/// share, cache and append to history.
const TOKEN_KEY: &str = "gravecord.token";

/// The token to sign in with: the URL fragment (`#t=…`) wins, so a pasted link carries
/// its own credentials without storing them; failing that, the token the page was given
/// through the sign-in box and kept in `localStorage`.
pub fn token() -> Option<String> {
    from_fragment().or_else(saved_token)
}

/// The token from the URL fragment: fragments are never sent to the server, so a
/// pasted link does not leak the token into an access log.
fn from_fragment() -> Option<String> {
    let window = web_sys::window()?;
    let hash = window.location().hash().ok()?;
    let stripped = hash.strip_prefix('#')?;
    let search = web_sys::UrlSearchParams::new_with_str(&stripped).ok()?;
    search.get("t")
}

/// The token the sign-in box stored, if there is one.
fn saved_token() -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    let token = storage.get_item(TOKEN_KEY).ok()??;
    (!token.is_empty()).then_some(token)
}

/// Whether a stored token exists, for the sign-in box to offer signing out.
pub fn has_saved_token() -> bool {
    saved_token().is_some()
}

/// `https://host:port/path` → `host:port`.
fn origin_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split('/').next()?;
    if authority.is_empty() { None } else { Some(authority.to_owned()) }
}

/// `https://host` → `https`.
fn scheme_of(url: &str) -> Option<String> {
    url.split_once("://").map(|(scheme, _)| scheme.to_owned())
}