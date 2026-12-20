use std::ops::Range;

use iced_core::{Background, Border, Color, Pixels, Point, Rectangle, Shadow, Size, mouse};

use super::{Item, defaults::*};
use crate::{
    Radii, Theme,
    token::{Interaction, Surface},
};

/// A styling function for a dropdown menu.
pub type StyleFn<'a> = Box<dyn Fn(&Theme) -> Style + 'a>;

/// The theme catalog of a dropdown menu.
pub trait Catalog {
    type Class<'a>;
    fn default<'a>() -> Self::Class<'a>;
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// The appearance of a dropdown menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub background: Background,
    pub border: Border,
    pub text_color: Color,
    pub disabled_text_color: Color,
    pub section_text_color: Color,
    pub leading_color: Color,
    pub check_color: Color,
    pub hover_background: Background,
    pub separator_color: Color,
    pub scrollbar_color: Color,
    pub shadow: Shadow,
}

/// A built-in Moonveil dropdown menu style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    #[default]
    Standard,
    Subtle,
}

/// A built-in variant or downstream custom style function.
pub enum Class<'a> {
    Variant(Variant),
    Custom(StyleFn<'a>),
}

impl Default for Class<'_> {
    fn default() -> Self {
        Self::Variant(Variant::default())
    }
}

impl<'a> From<Variant> for Class<'a> {
    fn from(variant: Variant) -> Self {
        Self::Variant(variant)
    }
}

impl<'a> From<StyleFn<'a>> for Class<'a> {
    fn from(style: StyleFn<'a>) -> Self {
        Self::Custom(style)
    }
}

impl Catalog for Theme {
    type Class<'a> = Class<'a>;

    fn default<'a>() -> Self::Class<'a> {
        Class::default()
    }

    fn style(&self, class: &Self::Class<'_>) -> Style {
        match class {
            Class::Variant(variant) => appearance(self, *variant),
            Class::Custom(style) => style(self),
        }
    }
}

/// Returns the style for a built-in menu variant.
pub fn appearance(theme: &Theme, variant: Variant) -> Style {
    let border = match variant {
        Variant::Standard => theme.colors().borders.standard,
        Variant::Subtle => theme.colors().borders.subtle,
    };

    Style {
        background: Background::Color(theme.surface(Surface::Overlay).into()),
        border: Border {
            color: border.into(),
            width: theme.appearance().border.hairline,
            radius: Radii::around(theme.appearance().radius.sm, MENU_PADDING).into(),
        },
        text_color: theme.colors().content.primary.into(),
        disabled_text_color: theme.colors().content.disabled.into(),
        section_text_color: theme.colors().content.muted.into(),
        leading_color: theme.colors().content.secondary.into(),
        check_color: theme.colors().accent.foreground.into(),
        hover_background: Background::Color(
            theme
                .interaction_on(Surface::Overlay, Interaction::Selected)
                .into(),
        ),
        separator_color: theme.colors().borders.subtle.into(),
        scrollbar_color: theme.colors().content.muted.into(),
        shadow: theme.appearance().shadow.popover.into(),
    }
}

/// How a dropdown menu determines its width.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Width {
    /// Sizes the menu to at least the default width, growing to match a wider trigger.
    #[default]
    Auto,
    /// Matches the trigger's laid-out width (floored at the minimum menu width).
    MatchTrigger,
    /// Uses an explicit width in pixels (floored at the minimum menu width).
    Fixed(f32),
}

impl From<Pixels> for Width {
    fn from(width: Pixels) -> Self {
        Self::Fixed(width.0)
    }
}

impl From<f32> for Width {
    fn from(width: f32) -> Self {
        Self::Fixed(width)
    }
}

impl From<u32> for Width {
    fn from(width: u32) -> Self {
        Self::Fixed(width as f32)
    }
}

/// Cached vertical offsets and row feature flags for a dropdown's items.
#[derive(Debug, Clone, Default)]
pub(super) struct Metrics {
    /// Cumulative item y-offsets relative to `menu.bounds.y + MENU_PADDING`.
    /// When built from `N` items, has length `N + 1` where `offsets[i]` is the
    /// top of item `i` and `offsets[N]` is the total height of all items.
    offsets: Vec<f32>,
    has_selected: bool,
    has_leading: bool,
}

impl Metrics {
    #[cfg(test)]
    pub(super) fn from_items<Message, Font>(items: &[Item<'_, Message, Font>]) -> Self {
        let mut metrics = Self::default();
        metrics.rebuild(items);
        metrics
    }

    pub(super) fn rebuild<Message, Font>(&mut self, items: &[Item<'_, Message, Font>]) {
        self.offsets.clear();
        self.offsets.reserve(items.len() + 1);
        self.offsets.push(0.0);

        let mut y = 0.0;
        let mut has_selected = false;
        let mut has_leading = false;

        for item in items {
            y += item_height(item);
            self.offsets.push(y);
            has_selected |= item.is_selected();
            has_leading |= item.has_leading();
        }

        self.has_selected = has_selected;
        self.has_leading = has_leading;
    }

    pub(super) fn clear(&mut self) {
        self.offsets = Vec::new();
        self.has_selected = false;
        self.has_leading = false;
    }

    pub(super) fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub(super) fn content_height(&self) -> f32 {
        MENU_PADDING * 2.0 + self.offsets.last().copied().unwrap_or(0.0)
    }

    pub(super) fn has_selected(&self) -> bool {
        self.has_selected
    }

    pub(super) fn has_leading(&self) -> bool {
        self.has_leading
    }

    pub(super) fn item_top(&self, index: usize) -> f32 {
        self.offsets[index]
    }

    pub(super) fn item_height(&self, index: usize) -> f32 {
        self.offsets[index + 1] - self.offsets[index]
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Layout {
    pub bounds: Rectangle,
    pub content_height: f32,
    pub scroll_offset: f32,
    pub has_selected: bool,
    pub has_leading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hit {
    Outside,
    Chrome,
    Row(usize),
}

pub(super) fn layout(
    metrics: &Metrics,
    scroll_offset: f32,
    trigger: Rectangle,
    width: Width,
    max_height: f32,
    offset: f32,
    viewport: Rectangle,
) -> Layout {
    let menu_width = match width {
        Width::Auto => trigger.width.max(DEFAULT_WIDTH),
        Width::MatchTrigger => trigger.width,
        Width::Fixed(width) => width,
    }
    .max(MIN_WIDTH);
    let content_height = metrics.content_height();
    let height = content_height
        .min(max_height)
        .min((viewport.height - EDGE_PADDING * 2.0).max(ITEM_HEIGHT));
    let bounds = place_menu(trigger, Size::new(menu_width, height), viewport, offset);
    Layout {
        bounds,
        content_height,
        has_selected: metrics.has_selected(),
        scroll_offset: scroll_offset.clamp(0.0, max_scroll_offset(content_height, bounds.height)),
        has_leading: metrics.has_leading(),
    }
}

pub(super) fn content_bounds(menu: &Layout) -> Rectangle {
    Rectangle {
        x: menu.bounds.x,
        y: menu.bounds.y + MENU_PADDING,
        width: menu.bounds.width,
        height: (menu.bounds.height - MENU_PADDING * 2.0).max(0.0),
    }
}

pub(super) fn item_height<Message, Font>(item: &Item<'_, Message, Font>) -> f32 {
    match item {
        Item::Action { .. } => ITEM_HEIGHT,
        Item::Section { .. } => SECTION_HEIGHT,
        Item::Separator => SEPARATOR_HEIGHT,
    }
}

pub(super) fn place_menu(
    trigger: Rectangle,
    size: Size,
    viewport: Rectangle,
    offset: f32,
) -> Rectangle {
    let right = viewport.x + viewport.width - EDGE_PADDING;
    let bottom = viewport.y + viewport.height - EDGE_PADDING;
    let below_y = trigger.y + trigger.height + offset;
    let above_y = trigger.y - size.height - offset;
    let below_space = bottom - below_y;
    let above_space = above_y - (viewport.y + EDGE_PADDING);
    let y = if below_space >= size.height || below_space >= above_space {
        below_y
    } else {
        above_y
    };
    Rectangle {
        x: trigger
            .x
            .min(right - size.width)
            .max(viewport.x + EDGE_PADDING),
        y: y.min(bottom - size.height).max(viewport.y + EDGE_PADDING),
        width: size.width,
        height: size.height,
    }
}

pub(super) fn item_bounds(metrics: &Metrics, index: usize, menu: &Layout) -> Rectangle {
    let y = menu.bounds.y + MENU_PADDING - menu.scroll_offset + metrics.item_top(index);
    row_bounds(menu, y, metrics.item_height(index))
}

/// Returns the range of item indices whose vertical span intersects `viewport`.
pub(super) fn visible_range(metrics: &Metrics, menu: &Layout, viewport: Rectangle) -> Range<usize> {
    let len = metrics.len();
    if len == 0 || viewport.height <= 0.0 {
        return 0..0;
    }

    let origin = menu.bounds.y + MENU_PADDING - menu.scroll_offset;
    let start = metrics.offsets[1..].partition_point(|&bottom| origin + bottom <= viewport.y);
    let end =
        metrics.offsets[..len].partition_point(|&top| origin + top < viewport.y + viewport.height);

    start.min(end)..end
}

/// Places a row horizontally, keeping it clear of the scrollbar when the menu scrolls.
fn row_bounds(menu: &Layout, y: f32, height: f32) -> Rectangle {
    let right_inset = if is_scrollable(menu) {
        SCROLLBAR_EDGE_PADDING + SCROLLBAR_WIDTH + SCROLLBAR_GAP
    } else {
        MENU_PADDING
    };

    Rectangle {
        x: menu.bounds.x + MENU_PADDING,
        y,
        width: menu.bounds.width - MENU_PADDING - right_inset,
        height,
    }
}

fn is_scrollable(menu: &Layout) -> bool {
    menu.content_height > menu.bounds.height
}

pub(super) fn scrollbar_track_bounds(menu: &Layout) -> Option<Rectangle> {
    is_scrollable(menu).then(|| Rectangle {
        x: menu.bounds.x + menu.bounds.width - SCROLLBAR_EDGE_PADDING - SCROLLBAR_WIDTH,
        y: menu.bounds.y + SCROLLBAR_EDGE_PADDING,
        width: SCROLLBAR_WIDTH,
        height: (menu.bounds.height - SCROLLBAR_EDGE_PADDING * 2.0).max(0.0),
    })
}
pub(super) fn scrollbar_thumb_bounds(menu: &Layout) -> Option<Rectangle> {
    let track = scrollbar_track_bounds(menu)?;
    let thumb_height = (menu.bounds.height / menu.content_height * track.height)
        .max(24.0)
        .min(track.height);
    let travel = (track.height - thumb_height).max(0.0);
    let max_offset = max_scroll_offset(menu.content_height, menu.bounds.height);
    let progress = if max_offset <= f32::EPSILON {
        0.0
    } else {
        menu.scroll_offset / max_offset
    };
    Some(Rectangle {
        x: track.x,
        y: track.y + progress.clamp(0.0, 1.0) * travel,
        width: track.width,
        height: thumb_height,
    })
}
pub(super) fn scrollbar_thumb_at_position(menu: &Layout, position: Point) -> Option<Rectangle> {
    let thumb = scrollbar_thumb_bounds(menu)?;
    scrollbar_thumb_hit_bounds(thumb)
        .contains(position)
        .then_some(thumb)
}
pub(super) fn scrollbar_thumb_hit_bounds(thumb: Rectangle) -> Rectangle {
    Rectangle {
        x: thumb.x - SCROLLBAR_HIT_PADDING,
        y: thumb.y - SCROLLBAR_HIT_PADDING / 2.0,
        width: thumb.width + SCROLLBAR_HIT_PADDING * 2.0,
        height: thumb.height + SCROLLBAR_HIT_PADDING,
    }
}
pub(super) fn scroll_offset_from_thumb_position(menu: &Layout, thumb_y: f32) -> f32 {
    let Some(track) = scrollbar_track_bounds(menu) else {
        return 0.0;
    };
    let Some(thumb) = scrollbar_thumb_bounds(menu) else {
        return 0.0;
    };
    let travel = track.height - thumb.height;
    if travel <= f32::EPSILON {
        return 0.0;
    }
    ((thumb_y - track.y) / travel).clamp(0.0, 1.0)
        * max_scroll_offset(menu.content_height, menu.bounds.height)
}

pub(super) fn hit_test(metrics: &Metrics, menu: &Layout, position: Point) -> Hit {
    if !menu.bounds.contains(position) {
        return Hit::Outside;
    }
    let content_bounds = content_bounds(menu);
    if !content_bounds.contains(position) {
        return Hit::Chrome;
    }
    let len = metrics.len();
    if len == 0 {
        return Hit::Chrome;
    }

    let origin = menu.bounds.y + MENU_PADDING - menu.scroll_offset;
    let index = metrics.offsets[1..].partition_point(|&bottom| origin + bottom < position.y);

    for candidate in index..(index + 2).min(len) {
        let bounds = item_bounds(metrics, candidate, menu);
        if bounds
            .intersection(&content_bounds)
            .is_some_and(|visible| visible.contains(position))
        {
            return Hit::Row(candidate);
        }
    }

    Hit::Chrome
}

pub(super) fn max_scroll_offset(content_height: f32, bounds_height: f32) -> f32 {
    (content_height - bounds_height).max(0.0)
}
pub(super) fn clamp_scroll_offset(offset: &mut f32, menu: &Layout) {
    *offset = offset.clamp(
        0.0,
        max_scroll_offset(menu.content_height, menu.bounds.height),
    );
}
pub(super) fn scroll_offset_for_item(metrics: &Metrics, index: usize, menu: &Layout) -> f32 {
    let item_top = metrics.item_top(index);
    let item_center = item_top + metrics.item_height(index) / 2.0;
    let visible_height = (menu.bounds.height - MENU_PADDING * 2.0).max(0.0);
    let mut offset = item_center - visible_height / 2.0;
    clamp_scroll_offset(&mut offset, menu);
    offset
}
pub(super) fn scroll_delta_y(delta: &mouse::ScrollDelta) -> f32 {
    match delta {
        mouse::ScrollDelta::Lines { y, .. } => -*y * SCROLL_LINE_HEIGHT,
        mouse::ScrollDelta::Pixels { y, .. } => -*y,
    }
}
pub(super) fn scroll_menu_by(offset: &mut f32, menu: &Layout, delta: &mouse::ScrollDelta) -> bool {
    let previous = *offset;
    *offset += scroll_delta_y(delta);
    clamp_scroll_offset(offset, menu);
    (*offset - previous).abs() > f32::EPSILON
}
