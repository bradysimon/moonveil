use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use iced_core::{
    Pixels, Size,
    text::{self, Paragraph as _, Text},
};

use super::item_height;
use crate::widget::dropdown::{Item, defaults::*};

/// Cached vertical offsets, row feature flags, and content width for a dropdown's items.
#[derive(Debug, Clone, Default)]
pub(in crate::widget::dropdown) struct Metrics {
    /// Cumulative item y-offsets relative to `menu.bounds.y + MENU_PADDING`.
    /// When built from `N` items, has length `N + 1` where `offsets[i]` is the
    /// top of item `i` and `offsets[N]` is the total height of all items.
    offsets: Vec<f32>,
    has_selected: bool,
    has_leading: bool,
    /// Widest required row width (excluding outer menu padding and scrollbar inset).
    measured_row_width: Option<f32>,
    measured_signature: Option<u64>,
    measured_font: Option<iced_core::Font>,
    measured_hint_factor: Option<u32>,
}

impl Metrics {
    #[cfg(test)]
    pub(in crate::widget::dropdown) fn from_items<Message, Font>(
        items: &[Item<'_, Message, Font>],
    ) -> Self {
        let mut metrics = Self::default();
        metrics.rebuild(items);
        metrics
    }

    #[cfg(test)]
    pub(in crate::widget::dropdown) fn from_items_measured<Message>(
        items: &[Item<'_, Message>],
        measure_text: impl FnMut(&str, Pixels) -> f32,
    ) -> Self {
        let mut metrics = Self::from_items(items);
        metrics.measured_row_width = Some(measure_row_width_with(
            items,
            metrics.has_leading,
            metrics.has_selected,
            measure_text,
        ));
        metrics
    }

    pub(in crate::widget::dropdown) fn rebuild<Message, Font>(
        &mut self,
        items: &[Item<'_, Message, Font>],
    ) {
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

    pub(in crate::widget::dropdown) fn needs_width_measurement<Renderer: text::Renderer>(
        &self,
        renderer: &Renderer,
    ) -> bool {
        self.measured_row_width.is_none()
            || self.measured_font != Some(renderer.font())
            || self.measured_hint_factor != renderer.hint_factor().map(f32::to_bits)
    }

    /// Measures and caches the widest row width using Top-K candidate pre-filtering
    /// so text shaping work stays bounded even for very large menus.
    pub(in crate::widget::dropdown) fn sync_measured_width<Message, Renderer: text::Renderer>(
        &mut self,
        items: &[Item<'_, Message>],
        renderer: &Renderer,
    ) {
        let font = renderer.font();
        let hint_factor = renderer.hint_factor().map(f32::to_bits);
        let signature = items_width_signature(
            items,
            self.has_leading,
            self.has_selected,
            font,
            hint_factor,
        );
        if self.measured_signature == Some(signature) && self.measured_row_width.is_some() {
            self.measured_font = Some(font);
            self.measured_hint_factor = hint_factor;
            return;
        }

        self.measured_row_width = Some(measure_row_width(
            items,
            self.has_leading,
            self.has_selected,
            renderer,
        ));
        self.measured_signature = Some(signature);
        self.measured_font = Some(font);
        self.measured_hint_factor = hint_factor;
    }

    pub(in crate::widget::dropdown) fn clear(&mut self) {
        self.offsets = Vec::new();
        self.has_selected = false;
        self.has_leading = false;
        self.measured_row_width = None;
        self.measured_signature = None;
        self.measured_font = None;
        self.measured_hint_factor = None;
    }

    pub(in crate::widget::dropdown) fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub(super) fn offsets(&self) -> &[f32] {
        &self.offsets
    }

    pub(super) fn measured_row_width(&self) -> Option<f32> {
        self.measured_row_width
    }

    pub(in crate::widget::dropdown) fn content_height(&self) -> f32 {
        MENU_PADDING * 2.0 + self.offsets.last().copied().unwrap_or(0.0)
    }

    pub(in crate::widget::dropdown) fn has_selected(&self) -> bool {
        self.has_selected
    }

    pub(in crate::widget::dropdown) fn has_leading(&self) -> bool {
        self.has_leading
    }

    pub(in crate::widget::dropdown) fn item_top(&self, index: usize) -> f32 {
        self.offsets[index]
    }

    pub(in crate::widget::dropdown) fn item_height(&self, index: usize) -> f32 {
        self.offsets[index + 1] - self.offsets[index]
    }
}

/// Tracks the K highest-scoring candidates for text width measurement.
struct TopK<const K: usize> {
    entries: [(usize, f32); K],
    len: usize,
    min_pos: usize,
}

impl<const K: usize> TopK<K> {
    fn new() -> Self {
        Self {
            entries: [(0, 0.0); K],
            len: 0,
            min_pos: 0,
        }
    }

    fn push(&mut self, index: usize, score: f32) {
        if score <= 0.0 {
            return;
        }
        if self.len < K {
            self.entries[self.len] = (index, score);
            if self.len == 0 || score < self.entries[self.min_pos].1 {
                self.min_pos = self.len;
            }
            self.len += 1;
        } else if score > self.entries[self.min_pos].1 {
            self.entries[self.min_pos] = (index, score);
            let mut min_pos = 0;
            for i in 1..K {
                if self.entries[i].1 < self.entries[min_pos].1 {
                    min_pos = i;
                }
            }
            self.min_pos = min_pos;
        }
    }

    fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.entries[..self.len].iter().map(|&(index, _)| index)
    }
}

/// Estimates relative display width in average glyph units for Top-K candidate selection.
fn estimate_text_units(text: &str) -> f32 {
    text.chars()
        .map(|ch| match ch {
            'i' | 'l' | 'j' | 't' | 'f' | 'r' | 'I' | '1' | '.' | ',' | ':' | ';' | '\'' | '!'
            | '|' | ' ' => 0.55,
            'W' | 'M' | '@' | '%' => 1.45,
            'A'..='Z' => 1.15,
            c if !c.is_ascii() => 1.75,
            _ => 1.0,
        })
        .sum()
}

fn items_width_signature<Message>(
    items: &[Item<'_, Message>],
    has_leading: bool,
    has_selected: bool,
    font: iced_core::Font,
    hint_factor: Option<u32>,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    items.len().hash(&mut hasher);
    has_leading.hash(&mut hasher);
    has_selected.hash(&mut hasher);
    font.hash(&mut hasher);
    hint_factor.hash(&mut hasher);

    for item in items {
        match item {
            Item::Action { title, .. } => {
                0u8.hash(&mut hasher);
                title.hash(&mut hasher);
            }
            Item::Section { title } => {
                1u8.hash(&mut hasher);
                title.hash(&mut hasher);
            }
            Item::Separator => {
                2u8.hash(&mut hasher);
            }
        }
    }

    hasher.finish()
}

fn measure_text_width<Renderer: text::Renderer>(
    renderer: &Renderer,
    content: &str,
    size: Pixels,
) -> f32 {
    let paragraph = Renderer::Paragraph::with_text(Text {
        content,
        bounds: Size::INFINITE,
        size,
        line_height: text::LineHeight::Relative(1.2),
        font: renderer.font(),
        align_x: text::Alignment::Default,
        align_y: iced_core::alignment::Vertical::Center,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
        ellipsis: text::Ellipsis::None,
        hint_factor: renderer.hint_factor(),
    });
    paragraph.min_width()
}

fn measure_row_width<Message, Renderer: text::Renderer>(
    items: &[Item<'_, Message>],
    has_leading: bool,
    has_selected: bool,
    renderer: &Renderer,
) -> f32 {
    measure_row_width_with(items, has_leading, has_selected, |content, size| {
        measure_text_width(renderer, content, size)
    })
}

fn measure_row_width_with<Message>(
    items: &[Item<'_, Message>],
    has_leading: bool,
    has_selected: bool,
    mut measure_text: impl FnMut(&str, Pixels) -> f32,
) -> f32 {
    let mut top_actions = TopK::<ACTION_WIDTH_CANDIDATES>::new();
    let mut top_sections = TopK::<SECTION_WIDTH_CANDIDATES>::new();

    for (index, item) in items.iter().enumerate() {
        match item {
            Item::Action { title, .. } => top_actions.push(index, estimate_text_units(title)),
            Item::Section { title } => top_sections.push(index, estimate_text_units(title)),
            Item::Separator => {}
        }
    }

    let leading_width = if has_leading {
        LEADING_SIZE + LEADING_GAP
    } else {
        0.0
    };
    let trailing_width = if has_selected {
        CHECK_SIZE + CHECK_GAP
    } else {
        0.0
    };

    let mut max_action_text: f32 = 0.0;
    for index in top_actions.indices() {
        if let Item::Action { title, .. } = &items[index] {
            max_action_text = max_action_text.max(measure_text(title, Pixels(ACTION_TEXT_SIZE)));
        }
    }

    let mut max_section_text: f32 = 0.0;
    for index in top_sections.indices() {
        if let Item::Section { title } = &items[index] {
            max_section_text = max_section_text.max(measure_text(title, Pixels(SECTION_TEXT_SIZE)));
        }
    }

    let action_row_width = if max_action_text > 0.0 {
        // Add 1px slack after ceiling so subpixel glyph rounding never triggers ellipsis.
        max_action_text.ceil()
            + 1.0
            + ITEM_HORIZONTAL_PADDING * 2.0
            + leading_width
            + trailing_width
    } else {
        0.0
    };

    let section_row_width = if max_section_text > 0.0 {
        max_section_text.ceil() + 1.0 + ITEM_HORIZONTAL_PADDING * 2.0
    } else {
        0.0
    };

    action_row_width.max(section_row_width)
}
