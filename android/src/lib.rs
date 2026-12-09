//! Spacebar core for Android.
//!
//! This is the smallest useful native core: a `cdylib` that links the workspace's
//! `dc-proto` and exposes the pinned client identity/endpoints over two ABIs:
//!
//! * a plain C ABI (`spacebar_core_version`) for any host, and
//! * one JNI method (`SpacebarCore.version()` in `sun.bird.spacebar.core`) for the
//!   Gradle app.
//!
//! Grow it by adding modules here and exporting more symbols; nothing in this crate
//! modifies the `gravecord` workspace.

use std::ffi::c_char;

/// Version and pinned endpoints of this core, as one human-readable line.
pub fn core_version() -> String {
    format!(
        "spacebar-core {} (dc-proto pin {}, api {}){}",
        env!("CARGO_PKG_VERSION"),
        dc_proto::pin::CLIENT_VERSION,
        dc_proto::pin::API_BASE,
        state_suffix(),
    )
}

#[cfg(feature = "state")]
fn state_suffix() -> &'static str {
    // Referencing a real item keeps `dc-state` genuinely linked, not merely declared.
    let _ = dc_state::confusables::SKELETON;
    " + dc-state"
}

#[cfg(not(feature = "state"))]
fn state_suffix() -> &'static str {
    ""
}

/// Copies the version line into `out` as a NUL-terminated string.
///
/// Returns the number of bytes the full line needs, excluding the NUL, so a caller
/// can size a buffer with `spacebar_core_version(null, 0) + 1`. At most `cap - 1`
/// bytes are written; the result is always NUL-terminated when `cap > 0`.
///
/// # Safety
/// `out` must be null, or valid for writes of `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn spacebar_core_version(out: *mut c_char, cap: usize) -> usize {
    let text = core_version();
    let bytes = text.as_bytes();
    if !out.is_null() && cap > 0 {
        let written = bytes.len().min(cap - 1);
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), out, written);
        *out.add(written) = 0;
    }
    bytes.len()
}

/// `sun.bird.spacebar.core.SpacebarCore.version(): String`
#[no_mangle]
pub extern "system" fn Java_sun_bird_spacebar_core_SpacebarCore_version<'local>(
    env: jni::JNIEnv<'local>,
    _class: jni::objects::JClass<'local>,
) -> jni::sys::jstring {
    match env.new_string(core_version()) {
        Ok(text) => text.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_reports_the_pin() {
        let line = core_version();
        assert!(line.contains(dc_proto::pin::CLIENT_VERSION));
        assert!(line.contains(dc_proto::pin::API_BASE));
    }

    #[test]
    fn c_abi_truncates_but_terminates() {
        let mut buffer = [0i8; 8];
        let needed = unsafe { spacebar_core_version(buffer.as_mut_ptr(), buffer.len()) };
        assert!(needed > buffer.len());
        assert_eq!(buffer[buffer.len() - 1], 0);
    }
}
