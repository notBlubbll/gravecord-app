//! The browser's `dc-http`: the same names, over `fetch`.
//!
//! On the desktop this is a pass-through to the real crate, so nothing about the shipping client
//! changes. On wasm the real crate cannot be built at all (wreq needs sockets and BoringSSL), so
//! the pieces `app` calls are implemented against `web-sys`.
#![cfg_attr(not(target_arch = "wasm32"), allow(unused_imports))]

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;

#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(target_arch = "wasm32")]
pub use wasm::*;