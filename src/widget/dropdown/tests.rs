use super::{defaults::*, menu::*, *};

const TEST_WIDTH: f32 = 220.0;
const VIEWPORT: Size = Size::new(800.0, 600.0);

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

fn trigger(width: f32) -> Rectangle {
    Rectangle::new(Point::new(10.0, 10.0), Size::new(width, 30.0))
}

fn layout_menu(metrics: &Metrics, trigger_width: f32, width: MenuWidth) -> menu::Layout {
    layout(
        metrics,
        0.0,
        trigger(trigger_width),
        width,
        MAX_HEIGHT,
        4.0,
        Rectangle::with_size(VIEWPORT),
    )
}

fn layout_scrolled(metrics: &Metrics, scroll_offset: f32, max_height: f32) -> menu::Layout {
    layout(
        metrics,
        scroll_offset,
        trigger(120.0),
        MenuWidth::Fixed(TEST_WIDTH),
        max_height,
        4.0,
        Rectangle::with_size(VIEWPORT),
    )
}

fn measure_chars(content: &str, size: Pixels) -> f32 {
    content.chars().count() as f32 * size.0 * 0.6
}

fn open_overlay(widget: &mut Dropdown<'_, Message, ()>, tree: &mut Tree) {
    let viewport = Rectangle::with_size(VIEWPORT);
    widget.diff(tree);
    widget.layout(tree, &(), &layout::Limits::new(Size::ZERO, VIEWPORT));
    let layout = iced_core::Layout::new(tree.size);
    let _ = widget.overlay(tree, layout, &(), &viewport, Vector::ZERO, VIEWPORT);
}

#[test]
fn opening_without_selection_leaves_no_active_item() {
    let items = menu();
    let mut state = State::new();
    state.open(&items);
    assert_eq!(state.active_index, None);
}

#[test]
fn keyboard_navigation_skips_headers_separators_and_disabled_items() {
    let items = menu();
    let mut state = State::new();
    state.open(&items);
    state.move_next(&items);
    assert_eq!(state.active_index, Some(1));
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
    let menu = layout_menu(&metrics, 120.0, MenuWidth::Fixed(TEST_WIDTH));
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
    let menu = layout_scrolled(&metrics, ITEM_HEIGHT, 100.0);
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
        MenuWidth::Fixed(TEST_WIDTH),
        MAX_HEIGHT,
        4.0,
        Rectangle::with_size(VIEWPORT),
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

    let clipped = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(TEST_WIDTH),
        MAX_HEIGHT,
        4.0,
        parent_viewport,
    );
    let menu = layout(
        &metrics,
        0.0,
        trigger,
        MenuWidth::Fixed(TEST_WIDTH),
        MAX_HEIGHT,
        4.0,
        Rectangle::with_size(VIEWPORT),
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
    let mut menu = layout_scrolled(&metrics, 0.0, 120.0);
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
    let menu = layout_scrolled(&metrics, 0.0, 120.0);
    let track = scrollbar_track_bounds(&menu).expect("scrollbar track");
    let row = item_bounds(&metrics, 0, &menu);

    assert!(row.x + row.width + SCROLLBAR_GAP <= track.x + f32::EPSILON);
}

/// If there's nothing to scroll, don't reserve room for the scrollbar.
#[test]
fn non_scrollable_rows_use_symmetric_padding() {
    let items = menu();
    let metrics = Metrics::from_items(&items);
    let menu = layout_menu(&metrics, 120.0, MenuWidth::Fixed(TEST_WIDTH));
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
fn opening_leaves_no_active_item_when_selected_is_disabled() {
    let items = vec![
        item("One", Message::One),
        item("Two", Message::Two).disabled(true).selected(true),
        item("Three", Message::Three),
    ];
    let mut state = State::new();
    state.open(&items);
    assert_eq!(state.active_index, None);
}

#[test]
fn scroll_offset_for_item_centers_selected_and_clamps_to_bounds() {
    let items = (0..20)
        .map(|index| item(format!("Item {index}"), Message::One).selected(index == 10))
        .collect::<Vec<_>>();
    let metrics = Metrics::from_items(&items);
    let menu = layout_scrolled(&metrics, 0.0, 120.0);

    assert_eq!(scroll_offset_for_item(&metrics, 0, &menu), 0.0);
    assert_eq!(
        scroll_offset_for_item(&metrics, 19, &menu),
        max_scroll_offset(menu.content_height, menu.bounds.height)
    );

    let mid_offset = scroll_offset_for_item(&metrics, 10, &menu);
    let scrolled_menu = layout_scrolled(&metrics, mid_offset, 120.0);
    let row = item_bounds(&metrics, 10, &scrolled_menu);
    let content = content_bounds(&scrolled_menu);
    assert!((row.center_y() - content.center_y()).abs() < 0.01);
}

#[test]
fn layout_respects_trigger_length() {
    for (width, expected_width) in [(Length::Fixed(100.0), 120.0), (Length::Fill, 320.0)] {
        let base = iced_widget::Space::new().width(width).height(24.0);
        let mut widget: Dropdown<'_, Message, ()> = dropdown(base, menu).padding([6.0, 10.0]);
        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);

        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, Size::new(320.0, 200.0)),
        );

        assert_eq!(tree.size, Size::new(expected_width, 36.0));
        assert_eq!(
            tree.children[0].size,
            Size::new(expected_width - 20.0, 24.0)
        );
        assert_eq!(tree.children[0].translation, Vector::new(10.0, 6.0));
    }
}

#[test]
fn opening_overlay_scrolls_to_selected_item_once() {
    let base = iced_widget::Space::new().width(120.0).height(24.0);
    let mut widget: Dropdown<'_, Message, ()> = dropdown(base, || {
        (0..20).map(|index| item(format!("Item {index}"), Message::One).selected(index == 15))
    })
    .max_height(120.0)
    .is_open(true);
    let mut tree = Tree::new(&widget);
    open_overlay(&mut widget, &mut tree);

    let state = tree.state.downcast_ref::<State>();
    assert!(state.scroll_offset > 0.0);
    assert!(!state.needs_initial_scroll);
}

/// Should a dropdown open with a selected item that's disabled,
/// we don't want to scroll to it since it's not focused.
#[test]
fn opening_overlay_does_not_scroll_to_disabled_selected_item() {
    let max_height = 120.0;
    let base = iced_widget::Space::new().width(120.0).height(24.0);
    let mut widget: Dropdown<'_, Message, ()> = dropdown(base, || {
        (0..20).map(|index| {
            item(format!("Item {index}"), Message::One)
                .disabled(index == 19)
                .selected(index == 19)
        })
    })
    .max_height(max_height)
    .is_open(true);
    let mut tree = Tree::new(&widget);
    open_overlay(&mut widget, &mut tree);

    let state = tree.state.downcast_ref::<State>();
    assert_eq!(state.active_index, None);
    assert_eq!(state.scroll_offset, 0.0);
}

#[test]
fn layout_tracks_whether_any_item_is_selected() {
    let unselected = Metrics::from_items(&[item("One", Message::One), item("Two", Message::Two)]);
    assert!(!layout_menu(&unselected, 120.0, MenuWidth::Fixed(TEST_WIDTH)).has_selected);

    let selected = Metrics::from_items(&[
        item("One", Message::One),
        item("Two", Message::Two).selected(true),
    ]);
    assert!(layout_menu(&selected, 120.0, MenuWidth::Fixed(TEST_WIDTH)).has_selected);
}

#[test]
fn auto_width_fits_content_and_grows_to_match_wider_trigger() {
    let items = vec![
        section("Release"),
        item("Deploy preview", Message::One),
        item("Promote to staging", Message::Two),
    ];
    let metrics = Metrics::from_items_measured(&items, |content, size| {
        content.chars().count() as f32 * size.0 * 0.7
    });

    let expected_content_width = (18.0 * ACTION_TEXT_SIZE * 0.7_f32).ceil()
        + 1.0
        + ITEM_HORIZONTAL_PADDING * 2.0
        + MENU_PADDING * 2.0;

    assert_eq!(
        layout_menu(&metrics, 80.0, MenuWidth::Auto).bounds.width,
        expected_content_width
    );
    assert_eq!(
        layout_menu(&metrics, 160.0, MenuWidth::Auto).bounds.width,
        expected_content_width
    );
    assert_eq!(
        layout_menu(&metrics, 280.0, MenuWidth::Auto).bounds.width,
        280.0
    );
}

#[test]
fn auto_width_respects_default_min_and_max_bounds() {
    let short = Metrics::from_items_measured(&[item("Ok", Message::One)], measure_chars);
    let long = Metrics::from_items_measured(
        &[item(
            "A very long menu action label that exceeds default maximum width",
            Message::One,
        )],
        measure_chars,
    );

    assert_eq!(
        layout_menu(&short, 60.0, MenuWidth::Auto).bounds.width,
        MIN_WIDTH
    );
    assert_eq!(
        layout_menu(&long, 60.0, MenuWidth::Auto).bounds.width,
        MAX_WIDTH
    );
    // A trigger wider than MAX_WIDTH still expands plain Auto to match the trigger.
    assert_eq!(
        layout_menu(&short, 400.0, MenuWidth::Auto).bounds.width,
        400.0
    );
}

#[test]
fn auto_width_min_and_max_override_defaults() {
    let short = Metrics::from_items_measured(&[item("Ok", Message::One)], measure_chars);
    let long = Metrics::from_items_measured(
        &[item(
            "A very long menu action label that exceeds default maximum width",
            Message::One,
        )],
        measure_chars,
    );

    assert_eq!(
        layout_menu(&short, 60.0, MenuWidth::Auto.min(80))
            .bounds
            .width,
        80.0
    );
    assert_eq!(
        layout_menu(&short, 60.0, MenuWidth::Auto.min(200))
            .bounds
            .width,
        200.0
    );
    assert_eq!(
        layout_menu(&long, 400.0, MenuWidth::Auto.max(200))
            .bounds
            .width,
        200.0
    );
    assert_eq!(
        layout_menu(&long, 60.0, MenuWidth::Auto.max(460))
            .bounds
            .width,
        460.0
    );
    assert_eq!(
        layout_menu(&short, 60.0, MenuWidth::Auto.max(100))
            .bounds
            .width,
        100.0
    );
}

#[test]
fn match_trigger_width_respects_default_and_explicit_bounds() {
    let metrics = Metrics::from_items(&menu());

    assert_eq!(
        layout_menu(&metrics, 160.0, MenuWidth::MatchTrigger)
            .bounds
            .width,
        160.0
    );
    assert_eq!(
        layout_menu(&metrics, 80.0, MenuWidth::MatchTrigger)
            .bounds
            .width,
        MIN_WIDTH
    );
    assert_eq!(
        layout_menu(&metrics, 60.0, MenuWidth::MatchTrigger.min(80))
            .bounds
            .width,
        80.0
    );
    assert_eq!(
        layout_menu(&metrics, 400.0, MenuWidth::MatchTrigger.min(100).max(240))
            .bounds
            .width,
        240.0
    );
}

#[test]
fn fixed_width_ignores_min_and_max_bounds() {
    let metrics = Metrics::from_items(&menu());

    assert_eq!(
        layout_menu(&metrics, 280.0, MenuWidth::Fixed(180.0))
            .bounds
            .width,
        180.0
    );
    assert_eq!(
        MenuWidth::Fixed(180.0).min(100).max(150),
        MenuWidth::Fixed(180.0)
    );
}

#[test]
fn menu_width_is_clamped_to_viewport_bounds() {
    let items = vec![item(
        "A long option title for a narrow screen",
        Message::One,
    )];
    let metrics = Metrics::from_items_measured(&items, |content, size| {
        content.chars().count() as f32 * size.0
    });
    let narrow_viewport = Rectangle::with_size(Size::new(180.0, 400.0));
    let expected_max = narrow_viewport.width - EDGE_PADDING * 2.0;

    for width in [
        MenuWidth::Auto,
        MenuWidth::Auto.max(500),
        MenuWidth::MatchTrigger,
        MenuWidth::Fixed(300.0),
    ] {
        let menu = layout(
            &metrics,
            0.0,
            trigger(260.0),
            width,
            MAX_HEIGHT,
            4.0,
            narrow_viewport,
        );
        assert_eq!(menu.bounds.width, expected_max);
        assert!(menu.bounds.x >= EDGE_PADDING);
        assert!(menu.bounds.x + menu.bounds.width <= narrow_viewport.width - EDGE_PADDING + 0.01);
    }
}

#[test]
fn top_k_measurement_caps_shaping_calls_and_finds_widest_item() {
    let mut items: Vec<Item<'static, Message>> = (0..2_000)
        .map(|i| item(format!("Option {i}"), Message::One))
        .collect();
    items.push(section("Short section"));
    items.push(item("WWWWWWWWWWWWWWWWWW widest action", Message::Two));

    let mut shape_calls = 0usize;
    let metrics = Metrics::from_items_measured(&items, |content, size| {
        shape_calls += 1;
        content.chars().count() as f32 * size.0 * 0.5
    });

    assert!(shape_calls <= ACTION_WIDTH_CANDIDATES + SECTION_WIDTH_CANDIDATES);

    let menu = layout(
        &metrics,
        0.0,
        trigger(100.0),
        MenuWidth::Auto.max(500),
        120.0,
        4.0,
        Rectangle::with_size(VIEWPORT),
    );
    let expected = (32.0 * ACTION_TEXT_SIZE * 0.5_f32).ceil()
        + 1.0
        + ITEM_HORIZONTAL_PADDING * 2.0
        + MENU_PADDING
        + SCROLLBAR_EDGE_PADDING
        + SCROLLBAR_WIDTH
        + SCROLLBAR_GAP;
    assert_eq!(menu.bounds.width, expected);
}

#[test]
fn scrollable_auto_width_accounts_for_scrollbar_and_row_chrome() {
    let items = (0..12)
        .map(|i| {
            item(format!("Action {i:02}"), Message::One)
                .leading(Leading::text(iced_core::Font::default(), '*'))
                .selected(i == 0)
        })
        .collect::<Vec<_>>();
    let metrics = Metrics::from_items_measured(&items, |content, _| content.len() as f32 * 10.0);

    let tall = layout(
        &metrics,
        0.0,
        trigger(100.0),
        MenuWidth::Auto,
        MAX_HEIGHT * 2.0,
        4.0,
        Rectangle::with_size(VIEWPORT),
    );
    let scrolled = layout(
        &metrics,
        0.0,
        trigger(100.0),
        MenuWidth::Auto,
        120.0,
        4.0,
        Rectangle::with_size(VIEWPORT),
    );

    let scrollbar_extra = (SCROLLBAR_EDGE_PADDING + SCROLLBAR_WIDTH + SCROLLBAR_GAP) - MENU_PADDING;
    assert_eq!(scrolled.bounds.width - tall.bounds.width, scrollbar_extra);
}

#[test]
fn dropdown_width_sets_trigger_width() {
    let base = iced_widget::Space::new().width(100.0).height(24.0);
    let mut widget: Dropdown<'_, Message, ()> =
        dropdown(base, menu).padding([6.0, 10.0]).width(100.0);
    let mut tree = Tree::new(&widget);
    widget.diff(&mut tree);

    widget.layout(
        &mut tree,
        &(),
        &layout::Limits::new(Size::ZERO, Size::new(400.0, 200.0)),
    );

    assert_eq!(tree.size, Size::new(100.0, 36.0));
    assert_eq!(tree.children[0].size, Size::new(80.0, 24.0));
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

    for scroll_offset in [0.0, 12.5, 137.0, 400.0, 10_000.0] {
        let menu = layout_scrolled(&metrics, scroll_offset, 120.0);
        let content = content_bounds(&menu);
        let expected: Vec<usize> = (0..items.len())
            .filter(|&index| {
                item_bounds(&metrics, index, &menu)
                    .intersection(&content)
                    .is_some()
            })
            .collect();
        let actual: Vec<usize> = visible_range(&metrics, &menu, content).collect();
        assert_eq!(
            actual, expected,
            "mismatch at scroll_offset={scroll_offset}"
        );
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
    let menu = layout_scrolled(&metrics, SECTION_HEIGHT, 120.0);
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
    let initial = vec![
        item("One", Message::One),
        item("Two", Message::Two),
        item("Three", Message::Three),
    ];
    let mut widget: Dropdown<'_, Message, ()> =
        dropdown(iced_widget::Space::new().width(120.0).height(24.0), || {
            initial
        })
        .is_open(true);
    let mut tree = Tree::new(&widget);
    open_overlay(&mut widget, &mut tree);

    let state = tree.state.downcast_mut::<State>();
    assert_eq!(state.metrics.len(), 3);
    assert!(!state.metrics.has_selected());
    assert!(!state.metrics_dirty);
    state.active_index = Some(2);

    // Replace items while open: shorter list with a selected item.
    let updated = vec![item("Only", Message::One).selected(true)];
    let mut updated_widget: Dropdown<'_, Message, ()> =
        dropdown(iced_widget::Space::new().width(120.0).height(24.0), || {
            updated
        })
        .is_open(true);
    open_overlay(&mut updated_widget, &mut tree);

    let state = tree.state.downcast_ref::<State>();
    assert_eq!(state.metrics.len(), 1);
    assert!(state.metrics.has_selected());
    assert_eq!(state.active_index, None);
    assert!(!state.metrics_dirty);
}

fn typeahead_items() -> Vec<Item<'static, Message>> {
    vec![
        section("Recent"),
        item("Apple", Message::One),
        item("Rebuild", Message::Two).disabled(true),
        separator(),
        item("Review", Message::One),
        item("Rename", Message::Two),
        item("Reset", Message::Three),
        item("Save", Message::One),
        item("Save As", Message::Two),
    ]
}

fn opened_state(items: &[Item<'_, Message>]) -> State {
    let mut state = State::new();
    state.open(items);
    state.metrics.rebuild(items);
    state.metrics_dirty = false;
    state
}

fn char_key(text: &str, modifiers: keyboard::Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Character(text.into()),
        modified_key: keyboard::Key::Character(text.into()),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: Some(text.into()),
        repeat: false,
    })
}

fn space_key(modifiers: keyboard::Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(key::Named::Space),
        modified_key: keyboard::Key::Named(key::Named::Space),
        physical_key: keyboard::key::Physical::Code(key::Code::Space),
        location: keyboard::Location::Standard,
        modifiers,
        text: Some(" ".into()),
        repeat: false,
    })
}

fn send_key(
    state: &mut State,
    items: &[Item<'_, Message>],
    event: &Event,
    now: Instant,
    max_height: f32,
) -> Vec<Message> {
    let class = <Theme as menu::Catalog>::default();
    let mut overlay = DropdownOverlay {
        state,
        items,
        menu_width: MenuWidth::Fixed(TEST_WIDTH),
        max_height,
        offset: 4.0,
        trigger: trigger(120.0),
        on_close: None,
        class: &class,
        window: VIEWPORT,
    };
    let mut bus = iced_core::shell::Bus::default();
    let mut shell = Shell::new(&window::Headless, iced_core::shell::Waker::noop(), &mut bus);
    overlay.handle_event_at(event, mouse::Cursor::Unavailable, &mut shell, now);
    bus.drain().map(|(message, _)| message).collect()
}

#[test]
fn typeahead_jumps_to_first_matching_prefix() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    assert!(state.typeahead(&items, "r", t0));
    assert_eq!(state.active_index, Some(4));
}

#[test]
fn typeahead_refines_match_as_more_characters_are_typed() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(4));

    state.typeahead(
        &items,
        "e",
        t0 + iced_core::time::Duration::from_millis(100),
    );
    assert_eq!(state.active_index, Some(4));

    state.typeahead(
        &items,
        "n",
        t0 + iced_core::time::Duration::from_millis(200),
    );
    assert_eq!(state.active_index, Some(5));
}

#[test]
fn typeahead_is_case_insensitive() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    state.typeahead(&items, "R", t0);
    state.typeahead(&items, "E", t0);
    state.typeahead(&items, "N", t0);
    assert_eq!(state.active_index, Some(5));
}

#[test]
fn typeahead_resets_after_timeout() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(4));

    let after_timeout = t0 + typeahead::DEFAULT_TIMEOUT + iced_core::time::Duration::from_millis(1);
    state.typeahead(&items, "s", after_timeout);
    assert_eq!(state.active_index, Some(7));
}

#[test]
fn typeahead_cycles_through_items_on_repeated_character() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(4));
    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(5));
    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(6));
    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(4));
}

#[test]
fn typeahead_prefers_repeated_character_prefix_before_cycling() {
    let items = vec![
        item("Review", Message::One),
        item("Rrule", Message::Two),
        item("Rename", Message::Three),
    ];
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(0));
    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(1));
}

#[test]
fn typeahead_skips_sections_separators_and_disabled_items() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    state.typeahead(&items, "r", t0);
    state.typeahead(&items, "e", t0);
    assert!(!state.typeahead(&items, "b", t0));
    assert_eq!(state.active_index, Some(4));
}

#[test]
fn typeahead_is_prefix_only_and_keeps_selection_on_miss() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    state.move_next(&items);
    let t0 = Instant::now();

    assert!(!state.typeahead(&items, "v", t0));
    assert_eq!(state.active_index, Some(1));
}

#[test]
fn typeahead_space_extends_active_query() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    for ch in ["s", "a", "v", "e"] {
        let messages = send_key(
            &mut state,
            &items,
            &char_key(ch, keyboard::Modifiers::empty()),
            t0,
            MAX_HEIGHT,
        );
        assert!(messages.is_empty());
    }
    assert_eq!(state.active_index, Some(7));

    let messages = send_key(
        &mut state,
        &items,
        &space_key(keyboard::Modifiers::empty()),
        t0,
        MAX_HEIGHT,
    );
    assert!(messages.is_empty());
    assert!(state.is_open);
    assert_eq!(state.active_index, Some(8));
}

#[test]
fn space_confirms_active_item_when_typeahead_is_idle() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    state.move_next(&items);
    let t0 = Instant::now();

    let messages = send_key(
        &mut state,
        &items,
        &space_key(keyboard::Modifiers::empty()),
        t0,
        MAX_HEIGHT,
    );
    assert_eq!(messages, vec![Message::One]);
    assert!(!state.is_open);
}

#[test]
fn space_confirms_after_typeahead_timeout() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    for ch in ["r", "e", "n"] {
        send_key(
            &mut state,
            &items,
            &char_key(ch, keyboard::Modifiers::empty()),
            t0,
            MAX_HEIGHT,
        );
    }
    assert_eq!(state.active_index, Some(5));

    let after_timeout = t0 + typeahead::DEFAULT_TIMEOUT + iced_core::time::Duration::from_millis(1);
    let messages = send_key(
        &mut state,
        &items,
        &space_key(keyboard::Modifiers::empty()),
        after_timeout,
        MAX_HEIGHT,
    );
    assert_eq!(messages, vec![Message::Two]);
    assert!(!state.is_open);
}

#[test]
fn typeahead_ignores_disallowed_modifiers() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    for modifiers in [
        keyboard::Modifiers::CTRL,
        keyboard::Modifiers::ALT,
        keyboard::Modifiers::LOGO,
    ] {
        send_key(
            &mut state,
            &items,
            &char_key("r", modifiers),
            t0,
            MAX_HEIGHT,
        );
        assert_eq!(state.active_index, None);
    }

    send_key(
        &mut state,
        &items,
        &char_key("R", keyboard::Modifiers::SHIFT),
        t0,
        MAX_HEIGHT,
    );
    assert_eq!(state.active_index, Some(4));
}

#[test]
fn typeahead_scrolls_matched_item_into_view() {
    let mut items: Vec<Item<'static, Message>> = (0..19)
        .map(|index| item(format!("Item {index}"), Message::One))
        .collect();
    items.push(item("Zebra", Message::Two));
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    send_key(
        &mut state,
        &items,
        &char_key("z", keyboard::Modifiers::empty()),
        t0,
        100.0,
    );
    assert_eq!(state.active_index, Some(19));
    assert!(state.scroll_offset > 0.0);
}

#[test]
fn arrow_navigation_clears_active_typeahead() {
    let items = typeahead_items();
    let mut state = opened_state(&items);
    let t0 = Instant::now();

    state.typeahead(&items, "r", t0);
    assert_eq!(state.active_index, Some(4));

    state.move_next(&items);
    assert_eq!(state.active_index, Some(5));

    state.typeahead(&items, "s", t0);
    assert_eq!(state.active_index, Some(7));
}

#[test]
fn select_marks_selected_option_and_publishes_option_message() {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Choice {
        Alpha,
        Beta,
        Gamma,
    }

    let label = |choice: &Choice| match choice {
        Choice::Alpha => "Alpha",
        Choice::Beta => "Beta",
        Choice::Gamma => "Gamma",
    };

    let mut widget: Dropdown<'_, Choice, ()> = super::select(
        Choice::Beta,
        [Choice::Alpha, Choice::Beta, Choice::Gamma],
        label,
        |choice| choice,
    );

    let items = widget.items.resolve();
    assert_eq!(items.len(), 3);
    assert!(!items[0].is_selected());
    assert!(items[1].is_selected());
    assert!(!items[2].is_selected());
    assert_eq!(items[0].message(), Some(&Choice::Alpha));
    assert_eq!(items[1].message(), Some(&Choice::Beta));
    assert_eq!(items[2].message(), Some(&Choice::Gamma));
}

fn send_event(
    state: &mut State,
    items: &[Item<'_, Message>],
    event: &Event,
    cursor: mouse::Cursor,
) {
    let class = <Theme as menu::Catalog>::default();
    let mut overlay = DropdownOverlay {
        state,
        items,
        menu_width: MenuWidth::Fixed(TEST_WIDTH),
        max_height: MAX_HEIGHT,
        offset: 4.0,
        trigger: trigger(120.0),
        on_close: None,
        class: &class,
        window: VIEWPORT,
    };
    let mut bus = iced_core::shell::Bus::default();
    let mut shell = Shell::new(&window::Headless, iced_core::shell::Waker::noop(), &mut bus);
    overlay.handle_event_at(event, cursor, &mut shell, Instant::now());
}

#[test]
fn cursor_moving_directly_outside_clears_active_item() {
    let items = menu();
    let mut state = opened_state(&items);
    let menu = layout_menu(&state.metrics, 120.0, MenuWidth::Fixed(TEST_WIDTH));
    let row = item_bounds(&state.metrics, 4, &menu).center();
    let outside = Point::new(menu.bounds.x + menu.bounds.width + 50.0, menu.bounds.y);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: row }),
        mouse::Cursor::Available(row),
    );
    assert_eq!(state.active_index, Some(4));

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: outside }),
        mouse::Cursor::Available(outside),
    );
    assert_eq!(state.active_index, None);
}

#[test]
fn cursor_leaving_window_clears_active_item_after_entering_menu() {
    let items = menu();
    let mut state = opened_state(&items);
    let menu = layout_menu(&state.metrics, 120.0, MenuWidth::Fixed(TEST_WIDTH));
    let row = item_bounds(&state.metrics, 1, &menu).center();

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: row }),
        mouse::Cursor::Available(row),
    );
    assert_eq!(state.active_index, Some(1));

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorLeft),
        mouse::Cursor::Unavailable,
    );
    assert_eq!(state.active_index, None);
}

/// We should preserve the focus of the selected item until the cursor enters the menu.
/// Helps make it clear which item is selected for keyboard navigation.
#[test]
fn cursor_moving_outside_before_entering_preserves_selected_focus() {
    let items = vec![
        item("One", Message::One),
        item("Two", Message::Two).selected(true),
        item("Three", Message::Three),
    ];
    let mut state = opened_state(&items);
    assert_eq!(state.active_index, Some(1));

    let menu = layout_menu(&state.metrics, 120.0, MenuWidth::Fixed(TEST_WIDTH));
    let on_trigger = trigger(120.0).center();
    let row = item_bounds(&state.metrics, 2, &menu).center();
    let outside = Point::new(menu.bounds.x + menu.bounds.width + 50.0, menu.bounds.y);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved {
            position: on_trigger,
        }),
        mouse::Cursor::Available(on_trigger),
    );
    assert_eq!(state.active_index, Some(1));

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorLeft),
        mouse::Cursor::Unavailable,
    );
    assert_eq!(state.active_index, Some(1));

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: row }),
        mouse::Cursor::Available(row),
    );
    assert_eq!(state.active_index, Some(2));

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: outside }),
        mouse::Cursor::Available(outside),
    );
    assert_eq!(state.active_index, None);
}

#[test]
fn cursor_moving_outside_before_entering_preserves_keyboard_focus() {
    let items = menu();
    let mut state = opened_state(&items);
    state.move_next(&items);
    assert_eq!(state.active_index, Some(1));

    let menu = layout_menu(&state.metrics, 120.0, MenuWidth::Fixed(TEST_WIDTH));
    let outside = Point::new(menu.bounds.x + menu.bounds.width + 50.0, menu.bounds.y);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: outside }),
        mouse::Cursor::Available(outside),
    );
    assert_eq!(state.active_index, Some(1));
}

#[test]
#[ignore]
fn bench_auto_width_measurement() {
    use iced_core::Renderer as _;
    use iced_core::text::{Paragraph as _, Renderer as _};
    use std::hint::black_box;
    use std::time::Instant;

    struct RealTextRenderer;

    impl iced_core::Renderer for RealTextRenderer {
        fn start_layer(&mut self, _bounds: Rectangle) {}
        fn end_layer(&mut self) {}
        fn start_transformation(&mut self, _transformation: iced_core::Transformation) {}
        fn end_transformation(&mut self) {}
        fn fill_quad(&mut self, _quad: Quad, _background: impl Into<Background>) {}
        fn allocate_image(
            &self,
            _handle: &iced_core::image::Handle,
            _callback: impl FnOnce(Result<iced_core::image::Allocation, iced_core::image::Error>)
            + Send
            + 'static,
        ) {
        }
        fn hint(&mut self, _scale: iced_core::renderer::Scale) {}
        fn scale(&self) -> Option<iced_core::renderer::Scale> {
            None
        }
        fn reset(&mut self, _new_bounds: Rectangle) {}
        fn settings(&self) -> iced_core::renderer::Settings {
            iced_core::renderer::Settings::default()
        }
    }

    impl text::Renderer for RealTextRenderer {
        type Paragraph = <iced_widget::Renderer as text::Renderer>::Paragraph;
        type Editor = <iced_widget::Renderer as text::Renderer>::Editor;

        const ICON_FONT: iced_core::Font = iced_core::Font::DEFAULT;
        const CHECKMARK_ICON: char = '✓';
        const ARROW_DOWN_ICON: char = '▼';
        const SCROLL_UP_ICON: char = '▲';
        const SCROLL_DOWN_ICON: char = '▼';
        const SCROLL_LEFT_ICON: char = '◀';
        const SCROLL_RIGHT_ICON: char = '▶';
        const ICED_LOGO: char = 'I';

        fn fill_paragraph(
            &mut self,
            _text: &Self::Paragraph,
            _position: Point,
            _color: Color,
            _clip_bounds: Rectangle,
        ) {
        }
        fn fill_editor(
            &mut self,
            _editor: &Self::Editor,
            _position: Point,
            _color: Color,
            _clip_bounds: Rectangle,
        ) {
        }
        fn fill_text(
            &mut self,
            _text: Text<String>,
            _position: Point,
            _color: Color,
            _clip_bounds: Rectangle,
        ) {
        }
    }

    fn naive_measure_all<M>(items: &[Item<'_, M>], renderer: &RealTextRenderer) -> f32 {
        let mut max_w = 0.0_f32;
        for item in items {
            let (content, size) = match item {
                Item::Action { title, .. } => (title.as_ref(), Pixels(ACTION_TEXT_SIZE)),
                Item::Section { title } => (title.as_ref(), Pixels(SECTION_TEXT_SIZE)),
                Item::Separator => continue,
            };
            let p = <RealTextRenderer as text::Renderer>::Paragraph::with_text(Text {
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
            max_w = max_w.max(p.min_width());
        }
        max_w
    }

    let renderer = RealTextRenderer;
    // Warm up cosmic-text font database once (one-time app startup cost).
    let warmup = vec![item("Warmup label", Message::One)];
    let warmup_w = naive_measure_all(&warmup, &renderer);
    assert!(
        warmup_w > 10.0,
        "expected real cosmic-text paragraph measurement, got {warmup_w}"
    );

    let templates = [
        "Deploy preview",
        "Promote to staging",
        "Rollback release",
        "Edit environment variables",
        "View audit trail",
        "Inspect build artifacts",
        "Download logs",
        "Restart worker pool",
        "Sync regional cluster configuration",
        "Verify checksum",
    ];
    let trigger = Rectangle::new(Point::new(10.0, 10.0), Size::new(120.0, 30.0));
    let viewport = Rectangle::with_size(Size::new(1280.0, 800.0));

    for &count in &[10usize, 100, 1_000, 10_000] {
        let items: Vec<Item<'static, Message>> = (0..count)
            .map(|i| match i % 12 {
                0 => section(format!("Group {i}")),
                11 => separator(),
                _ => item(
                    format!("{} #{i}", templates[i % templates.len()]),
                    Message::One,
                ),
            })
            .collect();

        // Accuracy check vs naive exact measurement.
        let exact_max_text = naive_measure_all(&items, &renderer);
        let expected_row = exact_max_text.ceil() + 1.0 + ITEM_HORIZONTAL_PADDING * 2.0;

        let mut check_metrics = Metrics::default();
        check_metrics.rebuild(&items);
        check_metrics.sync_measured_width(&items, &renderer);
        let check_menu = layout(
            &check_metrics,
            0.0,
            trigger,
            MenuWidth::Auto.max(1000),
            MAX_HEIGHT,
            4.0,
            viewport,
        );
        let right_inset = if check_menu.content_height > check_menu.bounds.height {
            SCROLLBAR_EDGE_PADDING + SCROLLBAR_WIDTH + SCROLLBAR_GAP
        } else {
            MENU_PADDING
        };
        let actual_row = check_menu.bounds.width - MENU_PADDING - right_inset;

        // 1. Naive full shaping of all N items.
        let naive_iters = match count {
            10 => 200,
            100 => 30,
            1_000 => 5,
            _ => 2,
        };
        let t0 = Instant::now();
        for _ in 0..naive_iters {
            black_box(naive_measure_all(black_box(&items), &renderer));
        }
        let naive_us = t0.elapsed().as_secs_f64() * 1e6 / naive_iters as f64;

        // 2. Top-K cold open (Metrics::rebuild + fresh sync_measured_width).
        let cold_iters = match count {
            10 => 200,
            100 => 100,
            1_000 => 50,
            _ => 20,
        };
        let mut metrics = Metrics::default();
        let t0 = Instant::now();
        for _ in 0..cold_iters {
            metrics.clear();
            metrics.rebuild(black_box(&items));
            metrics.sync_measured_width(black_box(&items), &renderer);
            black_box(metrics.content_height());
        }
        let cold_us = t0.elapsed().as_secs_f64() * 1e6 / cold_iters as f64;

        // 3. Warm sync after diff (unchanged items -> signature cache hit, 0 shaping).
        let warm_iters = match count {
            10 => 20_000,
            100 => 5_000,
            1_000 => 500,
            _ => 100,
        };
        let t0 = Instant::now();
        for _ in 0..warm_iters {
            metrics.rebuild(black_box(&items));
            metrics.sync_measured_width(black_box(&items), &renderer);
            black_box(metrics.content_height());
        }
        let warm_us = t0.elapsed().as_secs_f64() * 1e6 / warm_iters as f64;

        println!(
            "N={count:>6} | naive shape-all: {naive_us:>9.1} us | Top-K cold open: {cold_us:>7.1} us ({:>6.1}x) | warm diff hit: {warm_us:>7.2} us | width diff: {:.1} px",
            naive_us / cold_us,
            (actual_row - expected_row).abs(),
        );
    }
}
