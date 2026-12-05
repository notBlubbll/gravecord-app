use gpui::{
    div, prelude::*, rgb, App, Application, Context, Font, Render, Window, WindowOptions,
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

struct WebCounter {
    count: i32,
}

impl Render for WebCounter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // No system fonts exist on wasm: pin the tree to an embedded family
        // (registered in `run`) instead of the `.SystemUIFont` default.
        let font = Font {
            family: "IBM Plex Sans".into(),
            ..Default::default()
        };
        div()
            .font(font)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .size_full()
            .gap_4()
            .bg(rgb(0x1e1e2e))
            .text_color(rgb(0xcdd6f4))
            .child(format!("Count: {}", self.count))
            .child(
                div()
                    .id("increment-btn")
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(0x89b4fa))
                    .text_color(rgb(0x11111b))
                    .cursor_pointer()
                    .child("Increment")
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.count += 1;
                        cx.notify();
                    })),
            )
    }
}

#[wasm_bindgen]
pub fn run() {
    gpui_platform::web_init();

    #[cfg(feature = "multithreaded")]
    let app: Application = gpui_platform::application_with_web_backend(
        gpui_platform::WebBackendPreference::Auto,
    );

    #[cfg(not(feature = "multithreaded"))]
    let app: Application = gpui_platform::single_threaded_web();

    app.run(|cx: &mut App| {
        let fonts: Vec<Cow<[u8]>> = FONT_ASSETS.iter().map(|f| Cow::Borrowed(*f)).collect();
        cx.text_system()
            .add_fonts(fonts)
            .expect("failed to register embedded fonts");
        cx.open_window(
            WindowOptions {
                window_bounds: None,
                ..Default::default()
            },
            |_, cx| cx.new(|_| WebCounter { count: 0 }),
        )
        .unwrap();
    });
}