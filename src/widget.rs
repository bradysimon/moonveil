//! Iced widgets bound to Moonveil's concrete theme.

pub mod accordion;
pub mod alert;
pub mod badge;
pub mod button;
pub mod button_group;
pub mod canvas;
pub mod checkbox;
pub mod chip;
pub mod column;
pub mod combo_box;
mod composed;
pub mod container;
pub mod context_menu;
/// Macros for widgets that forward everything to a single inner widget.
mod delegate;
pub mod dialog;
pub mod drawer;
pub mod dropdown;
mod field;
pub mod float;
pub mod grid;
pub mod kbd;
pub mod keyed;
pub mod labeled;
pub mod lazy;
pub mod link;
#[cfg(feature = "markdown")]
pub mod markdown;
pub mod mouse_area;
pub mod overlay;
pub mod pick_list;
pub mod pin;
pub mod popover;
pub mod progress;
pub mod progress_bar;
pub mod radio;
pub mod responsive;
pub mod row;
pub mod rule;
pub mod scrollable;
pub mod segmented_control;
pub mod sensor;
pub mod slider;
pub mod snackbar;
pub mod split;
pub mod stack;
pub mod sticky;
pub mod svg;
pub mod tab_bar;
pub mod table;
pub mod text;
pub mod text_editor;
pub mod text_input;
pub mod themer;
pub mod toggle;
pub mod tooltip;
pub mod transition;
mod typeahead;

// These would ideally be in a separate widget crate but I don't want to set that up right now.
pub use crate::{column, row};

#[cfg(feature = "image")]
pub use iced_widget::{Image, image};
pub use iced_widget::{Space, Void, space, void};

pub use accordion::{Accordion, accordion};
pub use alert::{Alert, alert};
pub use badge::{Badge, badge};
pub use button::{Button, button};
pub use button_group::{ButtonGroup, button_group};
pub use canvas::{Canvas, canvas};
pub use checkbox::{Checkbox, checkbox};
pub use chip::{Chip, chip};
pub use column::{Column, column};
pub use combo_box::{ComboBox, combo_box};
pub use composed::{Compose, Composed};
pub use container::{
    Container, bottom, bottom_center, bottom_right, center, center_x, center_y, container, right,
    right_center,
};
pub use context_menu::{ContextMenu, context_menu};
pub use dialog::{Dialog, dialog};
pub use drawer::{Drawer, drawer};
pub use dropdown::{Dropdown, dropdown};
pub use float::{Float, float};
pub use grid::{Grid, grid};
pub use kbd::{Kbd, kbd};
pub use keyed::column as keyed_column;
pub use labeled::{IntoMessage, Labeled, labeled};
pub use lazy::{Lazy, lazy};
pub use link::{Link, link};
pub use mouse_area::{MouseArea, mouse_area};
pub use pick_list::{PickList, pick_list};
pub use pin::{Pin, pin};
pub use popover::{Popover, popover};
pub use progress::{Progress, progress};
pub use progress_bar::{ProgressBar, progress_bar};
pub use radio::{Radio, radio};
pub use responsive::{Responsive, responsive};
pub use row::{Row, row};
pub use rule::Rule;
pub use scrollable::{Scrollable, scrollable, scrollbar};
pub use segmented_control::{SegmentedControl, segmented_control};
pub use sensor::{Sensor, sensor};
pub use slider::{Slider, VerticalSlider, slider, vertical_slider};
pub use snackbar::{Snackbar, snackbar};
pub use split::{Split, split};
pub use stack::{Stack, hover, opaque, stack};
pub use sticky::{Sticky, sticky};
pub use svg::{Svg, svg};
pub use tab_bar::{TabBar, tab_bar};
pub use table::{Table, table};
pub use text::{Text, rich_text, span, text, value};
pub use text_editor::{TextEditor, text_editor};
pub use text_input::{TextInput, text_input};
pub use themer::{Themer, themer};
pub use toggle::{Toggle, toggle};
pub use tooltip::{Tooltip, tooltip};
pub use transition::{Transition, transition};
