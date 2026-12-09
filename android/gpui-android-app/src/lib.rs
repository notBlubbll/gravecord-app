//! Trivial GPUI app for Android on top of `gpui-android`.
//!
//! `android-activity` (native-activity) calls `android_main` on its native
//! thread; we initialise the GPUI Android platform and open one window with a
//! small GPUI view. Rendering goes through `gpui_wgpu` (wgpu/Vulkan or GLES).

use gpui::{
    App, Application, Context, IntoElement, Render, SharedString, Window, WindowOptions, div,
    prelude::*, rgb,
};

struct DemoView {
    text: SharedString,
}

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap_4()
            .bg(rgb(0x1e1e2e))
            .child(
                div()
                    .text_2xl()
                    .text_color(rgb(0xcdd6f4))
                    .child(self.text.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0xa6adc8))
                    .child("gpui-android + vendor/zed gpui"),
            )
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    use gpui_android::android::jni;

    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("gpui-android-app"),
    );
    jni::install_panic_hook();
    log::info!("android_main: entered");

    let _platform = jni::init_platform(&app);
    let Some(shared) = jni::shared_platform() else {
        log::error!("android_main: shared_platform() returned None");
        return;
    };

    Application::with_platform(shared.into_rc()).run(|cx: &mut App| {
        log::info!("Application::run callback: opening window");
        cx.open_window(
            WindowOptions {
                window_bounds: None,
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| DemoView {
                    text: "gravecord android".into(),
                })
            },
        )
        .expect("open_window failed");
        cx.activate(true);
    });

    log::info!("android_main: event loop exited");
}
