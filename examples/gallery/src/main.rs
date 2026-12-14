mod gallery;
mod message;
mod preview_themes;
mod section;
mod sections;
mod shared;
mod ui;

use gallery::Gallery;

fn main() -> iced::Result {
    #[cfg(target_arch = "wasm32")]
    load_monospace_font();

    let app = iced::application(Gallery::new, Gallery::update, Gallery::view)
        .title("Moonveil Gallery")
        .theme(Gallery::theme);

    #[cfg(target_arch = "wasm32")]
    let app =
        app.subscription(|_| iced::window::open_events().map(|_| message::Message::WindowOpened));

    app.run()
}

#[cfg(target_arch = "wasm32")]
fn load_monospace_font() {
    let mut fonts = iced::advanced::graphics::text::font_system()
        .write()
        .expect("font system lock");

    fonts.load_font(
        include_bytes!("../fonts/SourceCodePro-Regular.ttf")
            .as_slice()
            .into(),
    );
    fonts.load_font(
        include_bytes!("../fonts/SourceCodePro-It.ttf")
            .as_slice()
            .into(),
    );
    fonts.raw().db_mut().set_monospace_family("Source Code Pro");
}
