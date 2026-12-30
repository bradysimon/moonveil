# Moonveil

A custom theme and design framework for [iced](https://github.com/iced-rs/iced), 
with both styled versions of standard `iced` widgets and custom widgets.

![Gallery](./gallery.png)

Check out the wasm build of the Moonveil gallery to see what it offers, or
clone the project and run `cargo run -p gallery` to see it locally. The web
gallery requires WebGPU and works best in a desktop browser:

https://bradysimon.github.io/moonveil/

> Note: This crate is only available via GitHub while awaiting the next `iced`
release so that I can utilize the latest features on the `master` branch. I aim
to release a crates.io version once `iced` 0.15 is released.

## Quick start

Add the following to your `Cargo.toml`:

```toml
moonveil = { git = "https://github.com/bradysimon/moonveil", branch = "main" }
iced = { git = "https://github.com/iced-rs/iced", branch = "master" }
```

Then, import `moonveil` and use it instead of most `iced` widgets in your app.
Moonveil exposes its own widgets and `Widget` trait so that the Moonveil theme
is consistently used across the app.

```rust
use moonveil::widget::{button, column, text};
use moonveil::{Theme, Widget};

#[derive(Default)]
struct App {
    saved: bool,
}

#[derive(Debug, Clone)]
enum Message {
    Save,
}

impl App {
    fn theme(&self) -> Theme {
        Theme::default_dark()
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Save => self.saved = true,
        }
    }

    fn view(&self) -> impl Widget<Message> + '_ {
        column![
            text(if self.saved { "Saved" } else { "Ready" }),
            button(text("Save")).on_press(Message::Save),
        ]
        .spacing(12)
    }
}

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .theme(App::theme)
        .run()
}
```

## Theming

Theme generation is based on a `Definition`, which includes information about
the theme and the seed colors to generate the accessible colors. This theme
definition also includes non-color related settings, such as contrast targets
and polarity, that influence how the theme is generated.

The generated theme will include:

- Neutral surfaces and content roles
- Accent, success, warning, and danger semantic colors
- Eight categorical colors
- Syntax roles for code highlighting
- Borders, interaction states, radii, shadows

You can use all of these to build your app's UI similar to normal `iced`.
See all of the methods on `Theme` for what is available in the generated theme.
Color contrast is guaranteed to meet accessibility standards in all scenarios
except when animating between themes, where intermediate colors may not meet 
contrast requirements.

### Widget conventions

Moonveil widgets generally expose a `.class()` method that allows you to pass
a `Variant` that determines the style. Should you want to customize the style,
you can use `.style()` just like normal `iced` widgets and use `fn appearance`
that is commonly exported from custom widgets to tweak an existing style.

```rust
use moonveil::widget::button;

// Uses the built-in variants for styling
button("Show More")
    .on_press(Message::ShowMore)
    .class(button::Variant::Outline)

// Customizes an existing variant for styling
button("Expand")
    .on_press(Message::Expand)
    .style(|theme, status| button::Style {
        // Your customizations here...
        ..button::appearance(theme, status, button::Variant::Outline)
    })
```

### Appearance customization

Some non-color related aspects of the theme can be customized, such as radii,
borders, and shadows. These can be accessed through the theme with 
`theme.appearance()` and used as needed. Layout-affecting properties like 
`spacing` aren't a part of the `Theme` and are instead a module with `const`
definitions for convenience, e.g. `spacing::MD`.

## Custom widgets

Most widgets are styled versions of the default `iced` widgets, with themed
variants of the standard Iced API. Moonveil also provides custom widgets that
are either direct `Widget` implementations or `Composed` widgets that build
upon existing widgets:

**Actual widget implementations:**

- `Accordion`
- `ContextMenu`
- `Dialog`
- `Dropdown`
- `Popover`
- `Progress`
- `Snackbar`

**Composed widgets:**

- `Alert`
- `Badge`
- `Dialog`
- `Labeled`
- `Snackbar`
- `TabBar`

## Categorical colors

The themes include support for categorical colors, which can be used to
represent distinct categories or types of information in an app like charts,
tags, etc. Themes can either author these colors directly or rely on Moonveil
to generate them automatically based on the theme definition.

## Optional features

| Feature | Enables |
| :--- | :--- |
| markdown | Moonveil-styled Markdown parsing and rendering |
| highlighter | Theme-colored syntax highlighting for Markdown and text editors |
| image | Iced raster image widgets |
| open-links | Automatic URL opening in the system browser via `webbrowser` with `link::external` |

