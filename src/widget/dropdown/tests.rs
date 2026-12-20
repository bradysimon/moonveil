use super::{defaults::*, menu::*, *};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    One,
    Two,
    Three,
}

fn menu() -> Vec<Item<'static, Message>> {
    vec![
        section("Primary"),
        item("One", Message::One).leading(Leading::text(iced_core::Font::default(), '*')),
        separator(),
        item("Disabled", Message::Two).disabled(true),
        item("Three", Message::Three),
    ]
}

#[test]
fn opening_selects_first_enabled_action() {
    let items = menu();
    let mut state = State::new();
    state.open(&items);
    assert_eq!(state.active_index, Some(1));
}

#[test]
fn keyboard_navigation_skips_headers_separators_and_disabled_items() {
    let items = menu();
    let mut state = State::new();
    state.open(&items);
    state.move_next(&items);
    assert_eq!(state.active_index, Some(4));
    state.move_next(&items);
    assert_eq!(state.active_index, Some(1));
    state.move_previous(&items);
    assert_eq!(state.active_index, Some(4));
}

#[test]
fn disabled_items_have_no_message() {
    let items = menu();
    assert_eq!(items[3].message(), None);
}

#[test]
fn hit_testing_returns_disabled_rows_without_activating_them() {
    let items = menu();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        MAX_HEIGHT,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );
    assert_eq!(
        hit_test(&metrics, &menu, item_bounds(&metrics, 3, &menu).center()),
        Hit::Row(3)
    );
    assert!(!items[3].is_enabled());
}

#[test]
fn hidden_scrolled_rows_do_not_hit_through_padding() {
    let items = (0..8)
        .map(|index| item(format!("Item {index}"), Message::One))
        .collect::<Vec<_>>();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let menu = layout(
        &metrics,
        ITEM_HEIGHT,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        100.0,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );
    let position = Point::new(
        menu.bounds.x + MENU_PADDING + ITEM_HORIZONTAL_PADDING,
        menu.bounds.y + MENU_PADDING / 2.0,
    );
    assert_eq!(hit_test(&metrics, &menu, position), Hit::Chrome);
}

#[test]
fn menu_flips_above_trigger_near_viewport_bottom() {
    let items = menu();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(100.0, 560.0), Size::new(120.0, 30.0));
    let menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        MAX_HEIGHT,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );
    assert!(menu.bounds.y + menu.bounds.height <= trigger.y);
}

/// Ensures a menu opens below the trigger when possible,
/// even if part of the parent viewport is clipped (e.g. due to scrollable).
#[test]
fn menu_opens_below_when_overlay_has_room_beyond_parent_viewport() {
    let items = menu();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(100.0, 400.0), Size::new(120.0, 30.0));
    let parent_viewport = Rectangle::new(Point::new(0.0, 80.0), Size::new(800.0, 400.0));
    let overlay_viewport = Rectangle::with_size(Size::new(800.0, 600.0));

    let clipped = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        MAX_HEIGHT,
        4.0,
        parent_viewport,
    );
    let menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        MAX_HEIGHT,
        4.0,
        overlay_viewport,
    );

    assert!(clipped.bounds.y + clipped.bounds.height <= trigger.y);
    assert!(menu.bounds.y >= trigger.y + trigger.height);
}

#[test]
fn scroll_offset_is_clamped_to_content() {
    let items = (0..20)
        .map(|index| item(format!("Item {index}"), Message::One))
        .collect::<Vec<_>>();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let mut menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        120.0,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );
    let mut offset = 10_000.0;
    clamp_scroll_offset(&mut offset, &menu);
    menu.scroll_offset = offset;
    assert_eq!(
        offset,
        max_scroll_offset(menu.content_height, menu.bounds.height)
    );
}

/// We don't want the scrollbar to overlap with the selected item background.
#[test]
fn scrollable_rows_leave_a_gap_before_the_scrollbar() {
    let items = (0..20)
        .map(|index| item(format!("Item {index}"), Message::One))
        .collect::<Vec<_>>();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        120.0,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );
    let track = scrollbar_track_bounds(&menu).expect("scrollbar track");
    let row = item_bounds(&metrics, 0, &menu);

    assert!(row.x + row.width + SCROLLBAR_GAP <= track.x + f32::EPSILON);
}

/// If there's nothing to scroll, don't reserve room for the scrollbar.
#[test]
fn non_scrollable_rows_use_symmetric_padding() {
    let items = menu();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        MAX_HEIGHT,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );
    let row = item_bounds(&metrics, 1, &menu);

    assert_eq!(row.x - menu.bounds.x, MENU_PADDING);
    assert_eq!(
        menu.bounds.x + menu.bounds.width - (row.x + row.width),
        MENU_PADDING
    );
}

#[test]
fn menu_corners_are_concentric_with_control_corners() {
    let theme = Theme::default_dark();
    let style = menu::appearance(&theme, menu::Variant::Standard);

    assert_eq!(
        style.border.radius.top_left,
        theme.appearance().radius.sm + MENU_PADDING
    );
}

#[test]
fn opening_activates_selected_item() {
    let items = vec![
        section("Primary"),
        item("One", Message::One),
        item("Two", Message::Two).selected(true),
        item("Three", Message::Three),
    ];
    let mut state = State::new();
    state.open(&items);
    assert_eq!(state.active_index, Some(2));
}

#[test]
fn opening_falls_back_to_first_enabled_when_selected_is_disabled() {
    let items = vec![
        item("One", Message::One),
        item("Two", Message::Two).disabled(true).selected(true),
        item("Three", Message::Three),
    ];
    let mut state = State::new();
    state.open(&items);
    assert_eq!(state.active_index, Some(0));
}

#[test]
fn scroll_offset_for_item_centers_selected_and_clamps_to_bounds() {
    let items = (0..20)
        .map(|index| item(format!("Item {index}"), Message::One).selected(index == 10))
        .collect::<Vec<_>>();
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        120.0,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );

    assert_eq!(scroll_offset_for_item(&metrics, 0, &menu), 0.0);
    assert_eq!(
        scroll_offset_for_item(&metrics, 19, &menu),
        max_scroll_offset(menu.content_height, menu.bounds.height)
    );

    let mid_offset = scroll_offset_for_item(&metrics, 10, &menu);
    let scrolled_menu = layout(
        &metrics,
        mid_offset,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        120.0,
        4.0,
        Rectangle::with_size(Size::new(800.0, 600.0)),
    );
    let row = item_bounds(&metrics, 10, &scrolled_menu);
    let content = content_bounds(&scrolled_menu);
    assert!((row.center_y() - content.center_y()).abs() < 0.01);
}

#[test]
fn layout_respects_trigger_length() {
    let base = iced_widget::Space::new().width(Length::Fill).height(24.0);
    let mut widget: Dropdown<'_, Message, ()> = dropdown(base, menu());
    let mut tree = Tree::new(&widget);
    widget.diff(&mut tree);

    widget.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(320.0, 200.0)),
    );

    assert_eq!(tree.size.width, 320.0);
    assert_eq!(tree.size.height, 24.0);
}

#[test]
fn opening_overlay_scrolls_to_selected_item_once() {
    let items = (0..20)
        .map(|index| item(format!("Item {index}"), Message::One).selected(index == 15))
        .collect::<Vec<_>>();
    let base = iced_widget::Space::new().width(120.0).height(24.0);
    let mut widget: Dropdown<'_, Message, ()> =
        dropdown(base, items).max_height(120.0).is_open(true);
    let mut tree = Tree::new(&widget);
    widget.diff(&mut tree);
    let window = Size::new(800.0, 600.0);
    let viewport = Rectangle::with_size(window);

    widget.layout(&mut tree, &(), &layout::Limits::new(Size::ZERO, window));
    {
        let layout = iced_core::Layout::new(tree.size);
        let _ = widget.overlay(&mut tree, layout, &(), &viewport, Vector::ZERO, window);
    }

    let state = tree.state.downcast_ref::<State>();
    assert!(state.scroll_offset > 0.0);
    assert!(!state.needs_initial_scroll);
}

#[test]
fn layout_tracks_whether_any_item_is_selected() {
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let viewport = Rectangle::with_size(Size::new(800.0, 600.0));

    let unselected = vec![item("One", Message::One), item("Two", Message::Two)];
    let unselected_metrics = Metrics::from_items(&unselected);
    let unselected_menu = layout(
        &unselected_metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        MAX_HEIGHT,
        4.0,
        viewport,
    );
    assert!(!unselected_menu.has_selected);

    let selected = vec![
        item("One", Message::One),
        item("Two", Message::Two).selected(true),
    ];
    let selected_metrics = Metrics::from_items(&selected);
    let selected_menu = layout(
        &selected_metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        MAX_HEIGHT,
        4.0,
        viewport,
    );
    assert!(selected_menu.has_selected);
}

#[test]
fn menu_width_policies_resolve_expected_widths() {
    let items = menu();
    let metrics = Metrics::from_items(&items);
    let viewport = Rectangle::with_size(Size::new(800.0, 600.0));
    let narrow_trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(160.0, 30.0));
    let wide_trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(280.0, 30.0));
    let tiny_trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(80.0, 30.0));

    let auto_narrow = layout(
        &metrics,
        0.0,
        narrow_trigger,
        MenuWidth::Auto,
        MAX_HEIGHT,
        4.0,
        viewport,
    );
    let auto_wide = layout(
        &metrics,
        0.0,
        wide_trigger,
        MenuWidth::Auto,
        MAX_HEIGHT,
        4.0,
        viewport,
    );
    let match_narrow = layout(
        &metrics,
        0.0,
        narrow_trigger,
        MenuWidth::MatchTrigger,
        MAX_HEIGHT,
        4.0,
        viewport,
    );
    let match_tiny = layout(
        &metrics,
        0.0,
        tiny_trigger,
        MenuWidth::MatchTrigger,
        MAX_HEIGHT,
        4.0,
        viewport,
    );
    let fixed = layout(
        &metrics,
        0.0,
        wide_trigger,
        MenuWidth::Fixed(180.0),
        MAX_HEIGHT,
        4.0,
        viewport,
    );

    assert_eq!(auto_narrow.bounds.width, DEFAULT_WIDTH);
    assert_eq!(auto_wide.bounds.width, 280.0);
    assert_eq!(match_narrow.bounds.width, 160.0);
    assert_eq!(match_tiny.bounds.width, MIN_WIDTH);
    assert_eq!(fixed.bounds.width, 180.0);
}

#[test]
fn dropdown_width_sets_trigger_width() {
    let base = iced_widget::Space::new().width(Length::Shrink).height(24.0);
    let mut widget: Dropdown<'_, Message, ()> = dropdown(base, menu()).width(180.0);
    let mut tree = Tree::new(&widget);
    widget.diff(&mut tree);

    widget.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(400.0, 200.0)),
    );

    assert_eq!(tree.size.width, 180.0);
}

#[test]
fn visible_range_matches_rows_intersecting_scrolled_viewport() {
    let mut items = Vec::new();
    for group in 0..10 {
        items.push(section(format!("Group {group}")));
        items.push(item(format!("Action A {group}"), Message::One));
        items.push(item(format!("Action B {group}"), Message::Two));
        items.push(separator());
    }
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let viewport = Rectangle::with_size(Size::new(800.0, 600.0));

    for scroll_offset in [0.0, 12.5, 137.0, 400.0, 10_000.0] {
        let menu = layout(
            &metrics,
            scroll_offset,
            trigger,
            MenuWidth::Fixed(DEFAULT_WIDTH),
            120.0,
            4.0,
            viewport,
        );
        let content = content_bounds(&menu);
        let expected: Vec<usize> = (0..items.len())
            .filter(|&index| {
                item_bounds(&metrics, index, &menu)
                    .intersection(&content)
                    .is_some()
            })
            .collect();
        let actual: Vec<usize> = visible_range(&metrics, &menu, content).collect();
        assert_eq!(actual, expected, "mismatch at scroll_offset={scroll_offset}");
    }
}

#[test]
fn hit_test_matches_mixed_item_heights_and_scrolled_edges() {
    let mut items = Vec::new();
    for group in 0..6 {
        items.push(section(format!("Group {group}")));
        items.push(item(format!("Action {group}"), Message::One));
        items.push(separator());
    }
    let metrics = Metrics::from_items(&items);
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let viewport = Rectangle::with_size(Size::new(800.0, 600.0));
    let menu = layout(
        &metrics,
        SECTION_HEIGHT,
        trigger,
        MenuWidth::Fixed(DEFAULT_WIDTH),
        120.0,
        4.0,
        viewport,
    );
    let content = content_bounds(&menu);

    // Row 0 is scrolled exactly above the top of content_bounds; the top edge should hit row 1.
    let top_edge = Point::new(content.x + MENU_PADDING + 4.0, content.y);
    assert_eq!(hit_test(&metrics, &menu, top_edge), Hit::Row(1));

    // Every visible row's center should hit its exact index.
    for index in visible_range(&metrics, &menu, content) {
        let visible = item_bounds(&metrics, index, &menu)
            .intersection(&content)
            .expect("visible row");
        assert_eq!(hit_test(&metrics, &menu, visible.center()), Hit::Row(index));
    }
}

#[test]
fn diff_refreshes_cached_metrics_when_items_change_while_open() {
    let window = Size::new(800.0, 600.0);
    let viewport = Rectangle::with_size(window);

    let initial = vec![
        item("One", Message::One),
        item("Two", Message::Two),
        item("Three", Message::Three),
    ];
    let mut widget: Dropdown<'_, Message, ()> = dropdown(
        iced_widget::Space::new().width(120.0).height(24.0),
        initial,
    )
    .is_open(true);
    let mut tree = Tree::new(&widget);
    widget.diff(&mut tree);
    widget.layout(&mut tree, &(), &layout::Limits::new(Size::ZERO, window));
    {
        let layout = iced_core::Layout::new(tree.size);
        let _ = widget.overlay(&mut tree, layout, &(), &viewport, Vector::ZERO, window);
    }

    let state = tree.state.downcast_mut::<State>();
    assert_eq!(state.metrics.len(), 3);
    assert!(!state.metrics.has_selected());
    assert!(!state.metrics_dirty);
    state.active_index = Some(2);

    // Replace items while open: shorter list with a selected item.
    let updated = vec![item("Only", Message::One).selected(true)];
    let mut updated_widget: Dropdown<'_, Message, ()> = dropdown(
        iced_widget::Space::new().width(120.0).height(24.0),
        updated,
    )
    .is_open(true);
    updated_widget.diff(&mut tree);
    updated_widget.layout(&mut tree, &(), &layout::Limits::new(Size::ZERO, window));
    {
        let layout = iced_core::Layout::new(tree.size);
        let _ = updated_widget.overlay(&mut tree, layout, &(), &viewport, Vector::ZERO, window);
    }

    let state = tree.state.downcast_ref::<State>();
    assert_eq!(state.metrics.len(), 1);
    assert!(state.metrics.has_selected());
    assert_eq!(state.active_index, None);
    assert!(!state.metrics_dirty);
}
