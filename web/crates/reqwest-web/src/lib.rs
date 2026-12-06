//! The request layer's `reqwest` vocabulary, per target.
//!
//! On the desktop this is a pass-through to the real crate. On wasm the real crate cannot be
//! built (native TLS and sockets), so the types the client spells are provided from the
//! `http`/`url` crates `reqwest` re-exports them from — the same types, reached directly.
#![allow(unused_imports)]

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;

#[cfg(target_arch = "wasm32")]
pub use http::{Method, StatusCode, header};
#[cfg(target_arch = "wasm32")]
pub use url::Url;