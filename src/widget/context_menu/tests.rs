use super::{defaults::*, menu::*, *};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    One,
    Two,
    Three,
}

fn menu() -> Vec<Item<'static, Message>> {
    vec![
        item("One", Message::One),
        separator(),
        item("Disabled", Message::Two).disabled(true),
        submenu(
            "More",
            [
                item("Two", Message::Two),
                item("Three", Message::Three).shortcut(Shortcut::key('k').command()),
            ],
        ),
    ]
}

fn numbered(count: usize) -> Vec<Item<'static, Message>> {
    (0..count)
        .map(|index| item(format!("Item {index}"), Message::One))
        .collect()
}

fn metrics(max_height: f32) -> Metrics {
    Metrics {
        width: DEFAULT_WIDTH,
        max_height,
        viewport: Rectangle::with_size(Size::new(800.0, 600.0)),
        translation: Vector::ZERO,
    }
}

fn opened(_items: &[Item<'_, Message>], at: Point) -> State {
    let mut state = State::new();
    state.open(at);
    state
}

#[test]
fn opening_leaves_no_active_item() {
    let items = menu();
    let state = opened(&items, Point::ORIGIN);
    assert!(state.active_path.is_empty());
}

#[test]
fn keyboard_navigation_skips_separators_and_disabled_items() {
    let items = menu();
    let mut state = opened(&items, Point::ORIGIN);

    state.move_next(&items);
    assert_eq!(state.active_path, vec![0]);

    state.move_next(&items);
    assert_eq!(state.active_path, vec![3]);

    state.move_previous(&items);
    assert_eq!(state.active_path, vec![0]);
}

#[test]
fn keyboard_navigation_starts_from_ends_when_none_is_active() {
    let items = menu();
    let mut state = opened(&items, Point::ORIGIN);

    state.active_path.clear();
    state.move_next(&items);
    assert_eq!(state.active_path, vec![0]);

    state.active_path.clear();
    state.move_previous(&items);
    assert_eq!(state.active_path, vec![3]);
}

#[test]
fn keyboard_navigation_enters_and_leaves_submenus() {
    let items = menu();
    let mut state = opened(&items, Point::ORIGIN);
    state.move_next(&items);
    state.move_next(&items);
    state.enter_submenu(&items);
    assert_eq!(state.active_path, vec![3, 0]);

    state.move_next(&items);
    assert_eq!(state.active_path, vec![3, 1]);

    state.leave_submenu();
    assert_eq!(state.active_path, vec![3]);
}

#[test]
fn disabled_submenus_cannot_be_entered() {
    let items = vec![submenu("More", [item("Two", Message::Two)]).disabled(true)];
    let mut state = opened(&items, Point::ORIGIN);
    state.active_path = vec![0];
    state.enter_submenu(&items);

    assert_eq!(state.active_path, vec![0]);
    assert!(!items[0].is_enabled());
}

#[test]
fn shortcuts_find_nested_enabled_actions() {
    let items = menu();
    let key = keyboard::Key::Character("K".into());

    assert_eq!(
        item::shortcut_message(&items, &key, keyboard::Modifiers::COMMAND),
        Some(&Message::Three)
    );
}

#[test]
fn shortcuts_ignore_disabled_actions() {
    let items = vec![
        item("Disabled", Message::One)
            .shortcut(Shortcut::key('d').command())
            .disabled(true),
    ];
    let key = keyboard::Key::Character("d".into());

    assert_eq!(
        item::shortcut_message(&items, &key, keyboard::Modifiers::COMMAND),
        None
    );
}

#[test]
fn shortcut_labels_use_deterministic_modifier_order() {
    let label = Shortcut::key('p').command().shift().to_string();
    let expected = if cfg!(target_os = "macos") {
        "Cmd+Shift+P"
    } else {
        "Ctrl+Shift+P"
    };

    assert_eq!(label, expected);

    struct Formatted(Shortcut, bool);
    impl std::fmt::Display for Formatted {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.format_for_platform(f, self.1)
        }
    }

    let all = Shortcut::key('k').shift().alt().control().logo();
    assert_eq!(Formatted(all, true).to_string(), "Cmd+Ctrl+Opt+Shift+K");
    assert_eq!(Formatted(all, false).to_string(), "Ctrl+Alt+Super+Shift+K");
}

#[test]
fn shortcut_parts_use_symbols_and_deterministic_order() {
    use super::shortcut::{Icon, Part};

    let mac_shift_cmd = Shortcut::key('c').shift().logo();
    assert_eq!(
        mac_shift_cmd.parts_for_platform(true),
        vec![
            Part::Icon(Icon::Command),
            Part::Icon(Icon::Shift),
            Part::Character('C'),
        ]
    );

    let other_shift_ctrl = Shortcut::key('c').shift().control();
    assert_eq!(
        other_shift_ctrl.parts_for_platform(false),
        vec![
            Part::Text("Ctrl"),
            Part::Text("+"),
            Part::Text("Shift"),
            Part::Text("+"),
            Part::Character('C'),
        ]
    );

    let enter = Shortcut::key(key::Named::Enter).logo();
    assert_eq!(
        enter.parts_for_platform(true),
        vec![Part::Icon(Icon::Command), Part::Icon(Icon::Enter)]
    );

    let escape = Shortcut::key(key::Named::Escape);
    assert_eq!(escape.parts_for_platform(true), vec![Part::Text("Esc")]);
}

#[test]
fn disabled_items_clear_hover_path_instead_of_becoming_active() {
    let items = menu();
    let state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let disabled = item_bounds(&menus[0], 2);

    assert_eq!(path_at_position(&menus, disabled.center()), Some(vec![]));
}

#[test]
fn scrolled_hidden_rows_do_not_hover_through_menu_padding() {
    let items = numbered(8);
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.scroll_offsets = vec![ITEM_HEIGHT];
    let menus = stack(&items, &state, &metrics(100.0));
    let padding = Point::new(
        menus[0].bounds.x + MENU_PADDING + ITEM_HORIZONTAL_PADDING,
        menus[0].bounds.y + MENU_PADDING / 2.0,
    );

    assert_eq!(path_at_position(&menus, padding), Some(vec![]));
}

#[test]
fn menu_opens_at_translated_position() {
    let items = menu();
    let state = opened(&items, Point::new(20.0, 30.0));
    let metrics = Metrics {
        translation: Vector::new(100.0, 50.0),
        ..metrics(MAX_HEIGHT)
    };
    let menus = stack(&items, &state, &metrics);

    assert_eq!(menus[0].bounds.position(), Point::new(120.0, 80.0));
}

#[test]
fn root_menu_stays_within_viewport() {
    let items = menu();
    let state = opened(&items, Point::new(790.0, 590.0));
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let bounds = menus[0].bounds;

    assert!(bounds.x + bounds.width <= 800.0 - EDGE_PADDING);
    assert!(bounds.y + bounds.height <= 600.0 - EDGE_PADDING);
}

#[test]
fn submenu_aligns_first_row_with_parent_row() {
    let items = menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.active_path = vec![3];
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let parent_row = item_bounds(&menus[0], 3);
    let child_row = item_bounds(&menus[1], 0);

    assert_eq!(parent_row.y, child_row.y);
    assert!(menus[1].bounds.x > menus[0].bounds.x);
}

#[test]
fn submenu_flips_left_near_right_edge() {
    let items = menu();
    let mut state = opened(&items, Point::new(700.0, 10.0));
    state.active_path = vec![3];
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));

    assert!(menus[1].bounds.x < menus[0].bounds.x);
}

#[test]
fn safety_triangle_holds_motion_toward_right_opening_submenu() {
    let submenu = Rectangle::new(Point::new(198.0, 96.0), Size::new(120.0, 220.0));
    let from = Point::new(150.0, 110.0);

    assert!(safety_triangle_contains(
        from,
        submenu,
        Point::new(160.0, 118.0)
    ));
    assert!(!safety_triangle_contains(
        from,
        submenu,
        Point::new(150.0, 98.0)
    ));
    assert!(!safety_triangle_contains(
        from,
        submenu,
        Point::new(150.0, 130.0)
    ));
    assert!(!safety_triangle_contains(
        from,
        submenu,
        Point::new(140.0, 112.0)
    ));
}

#[test]
fn safety_triangle_holds_motion_toward_left_opening_submenu() {
    let submenu = Rectangle::new(Point::new(102.0, 96.0), Size::new(120.0, 220.0));
    let from = Point::new(270.0, 110.0);

    assert!(safety_triangle_contains(
        from,
        submenu,
        Point::new(260.0, 118.0)
    ));
    assert!(!safety_triangle_contains(
        from,
        submenu,
        Point::new(270.0, 98.0)
    ));
    assert!(!safety_triangle_contains(
        from,
        submenu,
        Point::new(280.0, 112.0)
    ));
}

#[test]
fn moving_vertically_to_a_sibling_is_not_aiming_at_submenu() {
    let items = vec![submenu("More", numbered(5)), item("Other", Message::Two)];
    let mut state = opened(&items, Point::new(100.0, 100.0));
    state.active_path = vec![0];
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let trigger = item_bounds(&menus[0], 0);
    let sibling = item_bounds(&menus[0], 1);
    let from = trigger.center();

    assert!(!is_aiming_at_submenu(
        &menus,
        from,
        Point::new(from.x, sibling.center_y())
    ));
    assert!(is_aiming_at_submenu(
        &menus,
        from,
        Point::new(from.x + 40.0, sibling.center_y())
    ));
}

#[test]
fn pointer_trail_returns_oldest_recent_position() {
    let mut state = State::new();

    assert_eq!(state.record_pointer(Point::new(0.0, 0.0)), None);
    for x in 1..POINTER_TRAIL_LEN {
        assert_eq!(
            state.record_pointer(Point::new(x as f32, 0.0)),
            Some(Point::ORIGIN)
        );
    }
    assert_eq!(
        state.record_pointer(Point::new(POINTER_TRAIL_LEN as f32, 0.0)),
        Some(Point::ORIGIN)
    );
    assert_eq!(
        state.record_pointer(Point::new(POINTER_TRAIL_LEN as f32 + 1.0, 0.0)),
        Some(Point::new(1.0, 0.0))
    );
}

#[test]
fn safety_hover_delay_keeps_current_path_until_timeout() {
    let mut state = State::new();
    state.active_path = vec![0, 2];
    state.track_pending_safety_hover(vec![1]);
    let start = Instant::now();
    let until = start + SAFETY_HOVER_DELAY;

    assert_eq!(
        state.advance_pending_safety_hover(start),
        SafetyHoverAdvance::Waiting { until }
    );
    assert_eq!(
        state.advance_pending_safety_hover(start + SAFETY_HOVER_DELAY / 2),
        SafetyHoverAdvance::Waiting { until }
    );
    assert_eq!(state.active_path, vec![0, 2]);

    assert_eq!(
        state.advance_pending_safety_hover(until),
        SafetyHoverAdvance::Activated
    );
    assert_eq!(state.active_path, vec![1]);
    assert_eq!(
        state.advance_pending_safety_hover(until),
        SafetyHoverAdvance::Idle
    );
}

#[test]
fn safety_hover_delay_restarts_for_new_candidate() {
    let mut state = State::new();
    state.active_path = vec![0, 2];
    state.track_pending_safety_hover(vec![1]);
    let start = Instant::now();
    let _ = state.advance_pending_safety_hover(start);

    state.track_pending_safety_hover(vec![3]);

    let restarted = start + SAFETY_HOVER_DELAY;
    assert_eq!(
        state.advance_pending_safety_hover(restarted),
        SafetyHoverAdvance::Waiting {
            until: restarted + SAFETY_HOVER_DELAY
        }
    );
    assert_eq!(state.active_path, vec![0, 2]);
    assert_eq!(
        state.advance_pending_safety_hover(restarted + SAFETY_HOVER_DELAY),
        SafetyHoverAdvance::Activated
    );
    assert_eq!(state.active_path, vec![3]);
}

#[test]
fn scroll_target_prefers_deepest_menu_under_cursor() {
    let items = vec![submenu("More", numbered(20))];
    let mut state = opened(&items, Point::new(100.0, 100.0));
    state.active_path = vec![0];
    let menus = stack(&items, &state, &metrics(120.0));

    assert_eq!(
        scroll_level_at_position(&menus, menus[1].bounds.center()),
        Some(1)
    );
}

#[test]
fn menu_background_counts_as_inside_and_scrolls() {
    let items = numbered(20);
    let state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(100.0));
    let background = Point::new(
        menus[0].bounds.x + MENU_PADDING / 2.0,
        menus[0].bounds.center_y(),
    );

    assert!(contains(&menus, background));
    assert_eq!(scroll_level_at_position(&menus, background), Some(0));
}

#[test]
fn keyboard_navigation_scrolls_nested_active_item_into_view() {
    let items = vec![submenu("More", numbered(20))];
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.active_path = vec![0, 15];
    let metrics = metrics(100.0);

    ensure_active_visible(&items, &mut state, &metrics);
    assert!(state.scroll_offsets[1] > 0.0);

    let menus = stack(&items, &state, &metrics);
    let submenu = &menus[1];
    let row = item_bounds(submenu, 15);

    assert!(row.y >= submenu.bounds.y + MENU_PADDING);
    assert!(row.y + row.height <= submenu.bounds.y + submenu.bounds.height - MENU_PADDING);
}

#[test]
fn scrollbar_drag_position_maps_to_scroll_offset() {
    let items = numbered(20);
    let state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(100.0));
    let menu = &menus[0];
    let track = scrollbar_track_bounds(menu).expect("scrollbar track");
    let thumb = scrollbar_thumb_bounds(menu).expect("scrollbar thumb");

    let offset = scroll_offset_from_thumb_position(menu, track.y + track.height - thumb.height);

    assert!((offset - max_scroll_offset(menu)).abs() < f32::EPSILON);
}

#[test]
fn wheel_scroll_delta_matches_iced_scroll_direction() {
    assert_eq!(
        scroll_delta_y(&mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 }),
        SCROLL_LINE_HEIGHT
    );
    assert_eq!(
        scroll_delta_y(&mouse::ScrollDelta::Pixels { x: 0.0, y: -12.0 }),
        12.0
    );
}

#[test]
fn scroll_by_updates_nested_submenu_offset() {
    let items = vec![submenu("More", numbered(20))];
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.active_path = vec![0];
    let menus = stack(&items, &state, &metrics(100.0));

    assert!(scroll_by(&mut state, &menus, 1, SCROLL_LINE_HEIGHT));
    assert_eq!(state.scroll_offsets[1], SCROLL_LINE_HEIGHT);
    assert!(scroll_by(&mut state, &menus, 1, -SCROLL_LINE_HEIGHT * 10.0));
    assert_eq!(state.scroll_offsets[1], 0.0);
    assert!(!scroll_by(&mut state, &menus, 1, -SCROLL_LINE_HEIGHT));
}

#[test]
fn stack_preserves_deep_submenu_scroll_offset() {
    let items = vec![submenu("Convert", [submenu("Export As", numbered(20))])];
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.active_path = vec![0, 0];
    let metrics = metrics(100.0);
    let menus = stack(&items, &state, &metrics);

    assert!(scroll_by(&mut state, &menus, 2, SCROLL_LINE_HEIGHT));
    let menus = stack_mut(&items, &mut state, &metrics);

    assert_eq!(state.scroll_offsets[2], SCROLL_LINE_HEIGHT);
    assert_eq!(menus[2].scroll_offset, SCROLL_LINE_HEIGHT);
}

#[test]
fn scrollable_rows_leave_a_gap_before_the_scrollbar() {
    let items = numbered(20);
    let state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(100.0));
    let track = scrollbar_track_bounds(&menus[0]).expect("scrollbar track");
    let row = item_bounds(&menus[0], 0);

    assert!(row.x + row.width + SCROLLBAR_GAP <= track.x + f32::EPSILON);
}

#[test]
fn non_scrollable_rows_use_symmetric_padding() {
    let items = numbered(3);
    let state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let row = item_bounds(&menus[0], 0);

    assert_eq!(row.x - menus[0].bounds.x, MENU_PADDING);
    assert_eq!(
        menus[0].bounds.x + menus[0].bounds.width - (row.x + row.width),
        MENU_PADDING
    );
}

#[test]
fn scrollbar_thumb_hit_test_allows_horizontal_slop() {
    let items = numbered(20);
    let state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(100.0));
    let thumb = scrollbar_thumb_bounds(&menus[0]).expect("scrollbar thumb");
    let position = Point::new(thumb.x - SCROLLBAR_HIT_PADDING + 1.0, thumb.center_y());

    assert_eq!(
        scrollbar_thumb_at_position(&menus, position).map(|(level, _)| level),
        Some(0)
    );
}

#[test]
fn menu_corners_are_concentric_with_control_corners() {
    let theme = Theme::default_dark();
    let style = appearance(&theme, Variant::Standard);

    assert_eq!(
        style.border.radius.top_left,
        theme.appearance().radius.sm + MENU_PADDING
    );
}

fn typeahead_menu() -> Vec<Item<'static, Message>> {
    vec![
        item("Apple", Message::One),
        item("Rebuild", Message::Two).disabled(true),
        separator(),
        item("Review", Message::One),
        item("Rename", Message::Two),
        submenu(
            "Share",
            [
                item("Copy Link", Message::One),
                item("Save", Message::Two),
                item("Save As", Message::Three),
            ],
        ),
        submenu("Secret", [item("Hidden", Message::One)]).disabled(true),
    ]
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
    let class = <Theme as Catalog>::default();
    let mut overlay = ContextMenuOverlay {
        state,
        items,
        width: DEFAULT_WIDTH,
        max_height,
        translation: Vector::ZERO,
        trigger: Rectangle::with_size(Size::new(800.0, 600.0)),
        class: &class,
        window: Size::new(800.0, 600.0),
    };
    let mut bus = iced_core::shell::Bus::default();
    let mut shell = Shell::new(&window::Headless, iced_core::shell::Waker::noop(), &mut bus);
    overlay.handle_event_at(event, mouse::Cursor::Unavailable, &mut shell, now);
    bus.drain().map(|(message, _)| message).collect()
}

#[test]
fn typeahead_refines_root_action_selection() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let t0 = Instant::now();

    assert!(state.typeahead(&items, "r", t0));
    assert_eq!(state.active_path, vec![3]);
    assert!(state.typeahead(&items, "e", t0));
    assert_eq!(state.active_path, vec![3]);
    assert!(state.typeahead(&items, "n", t0));
    assert_eq!(state.active_path, vec![4]);
}

#[test]
fn typeahead_matches_enabled_submenu_without_auto_entering() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let t0 = Instant::now();

    assert!(state.typeahead(&items, "s", t0));
    assert_eq!(state.active_path, vec![5]);
    assert!(!state.typeahead(&items, "e", t0));
    assert_eq!(state.active_path, vec![5]);
}

#[test]
fn typeahead_searches_only_active_submenu() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let t0 = Instant::now();
    state.active_path = vec![5];
    state.enter_submenu(&items);

    assert!(!state.typeahead(&items, "r", t0));
    assert_eq!(state.active_path, vec![5, 0]);

    let after = t0 + typeahead::DEFAULT_TIMEOUT + iced_core::time::Duration::from_millis(1);
    assert!(state.typeahead(&items, "s", after));
    assert_eq!(state.active_path, vec![5, 1]);
}

#[test]
fn entering_and_leaving_submenu_clears_typeahead() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let t0 = Instant::now();

    state.typeahead(&items, "s", t0);
    assert_eq!(state.active_path, vec![5]);

    state.enter_submenu(&items);
    assert!(state.typeahead(&items, "s", t0));
    assert_eq!(state.active_path, vec![5, 1]);

    state.leave_submenu();
    assert!(state.typeahead(&items, "a", t0));
    assert_eq!(state.active_path, vec![0]);
}

#[test]
fn typeahead_recovers_when_active_path_is_empty() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.active_path.clear();

    assert!(state.typeahead(&items, "r", Instant::now()));
    assert_eq!(state.active_path, vec![3]);
}

#[test]
fn typeahead_space_extends_active_query_in_submenu() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let t0 = Instant::now();
    state.active_path = vec![5, 0];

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
    assert_eq!(state.active_path, vec![5, 1]);

    let messages = send_key(
        &mut state,
        &items,
        &space_key(keyboard::Modifiers::empty()),
        t0,
        MAX_HEIGHT,
    );
    assert!(messages.is_empty());
    assert!(state.is_open());
    assert_eq!(state.active_path, vec![5, 2]);
}

#[test]
fn space_confirms_action_when_typeahead_is_idle() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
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
    assert!(!state.is_open());
}

#[test]
fn shortcuts_take_precedence_over_typeahead() {
    let items = vec![
        item("Apple", Message::One),
        item("Review", Message::Two).shortcut(Shortcut::new(
            keyboard::Modifiers::empty(),
            Key::Character('r'),
        )),
    ];
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let t0 = Instant::now();

    let messages = send_key(
        &mut state,
        &items,
        &char_key("r", keyboard::Modifiers::empty()),
        t0,
        MAX_HEIGHT,
    );
    assert_eq!(messages, vec![Message::Two]);
    assert!(!state.is_open());
}

#[test]
fn typeahead_ignores_disallowed_modifiers() {
    let items = typeahead_menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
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
        assert!(state.active_path.is_empty());
    }

    send_key(
        &mut state,
        &items,
        &char_key("R", keyboard::Modifiers::SHIFT),
        t0,
        MAX_HEIGHT,
    );
    assert_eq!(state.active_path, vec![3]);
}

#[test]
fn typeahead_scrolls_matched_submenu_item_into_view() {
    let mut children = numbered(19);
    children.push(item("Zebra", Message::Two));
    let items = vec![submenu("More", children)];
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.active_path = vec![0, 0];

    send_key(
        &mut state,
        &items,
        &char_key("z", keyboard::Modifiers::empty()),
        Instant::now(),
        100.0,
    );
    assert_eq!(state.active_path, vec![0, 19]);
    assert!(state.scroll_offsets.get(1).copied().unwrap_or(0.0) > 0.0);
}

fn send_event(
    state: &mut State,
    items: &[Item<'_, Message>],
    event: &Event,
    cursor: mouse::Cursor,
) {
    let class = <Theme as Catalog>::default();
    let mut overlay = ContextMenuOverlay {
        state,
        items,
        width: DEFAULT_WIDTH,
        max_height: MAX_HEIGHT,
        translation: Vector::ZERO,
        trigger: Rectangle::with_size(Size::new(800.0, 600.0)),
        class: &class,
        window: Size::new(800.0, 600.0),
    };
    let mut bus = iced_core::shell::Bus::default();
    let mut shell = Shell::new(&window::Headless, iced_core::shell::Waker::noop(), &mut bus);
    overlay.handle_event_at(event, cursor, &mut shell, Instant::now());
}

#[test]
fn cursor_moving_directly_outside_root_menu_clears_focus() {
    let items = menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let row = item_bounds(&menus[0], 0).center();
    let outside = Point::new(
        menus[0].bounds.x + menus[0].bounds.width + 50.0,
        menus[0].bounds.y,
    );

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: row }),
        mouse::Cursor::Available(row),
    );
    assert_eq!(state.active_path, vec![0]);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: outside }),
        mouse::Cursor::Available(outside),
    );
    assert_eq!(state.active_path, Vec::<usize>::new());
}

#[test]
fn cursor_moving_outside_submenu_clears_leaf_focus_but_keeps_submenu_open() {
    let items = menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.active_path = vec![3, 1];
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let submenu_row = item_bounds(&menus[1], 1).center();
    let outside = Point::new(
        menus[1].bounds.x + menus[1].bounds.width + 50.0,
        menus[1].bounds.y,
    );

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved {
            position: submenu_row,
        }),
        mouse::Cursor::Available(submenu_row),
    );
    assert_eq!(state.active_path, vec![3, 1]);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: outside }),
        mouse::Cursor::Available(outside),
    );
    assert_eq!(state.active_path, vec![3]);
}

#[test]
fn cursor_leaving_window_clears_leaf_focus_consistently() {
    let items = menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let root_row = item_bounds(&menus[0], 0).center();

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: root_row }),
        mouse::Cursor::Available(root_row),
    );
    assert_eq!(state.active_path, vec![0]);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorLeft),
        mouse::Cursor::Unavailable,
    );
    assert_eq!(state.active_path, Vec::<usize>::new());

    state.active_path = vec![3, 0];
    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let submenu_row = item_bounds(&menus[1], 0).center();
    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved {
            position: submenu_row,
        }),
        mouse::Cursor::Available(submenu_row),
    );
    assert_eq!(state.active_path, vec![3, 0]);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorLeft),
        mouse::Cursor::Unavailable,
    );
    assert_eq!(state.active_path, vec![3]);
}

#[test]
fn cursor_moving_outside_before_entering_preserves_keyboard_focus() {
    let items = menu();
    let mut state = opened(&items, Point::new(10.0, 10.0));
    state.move_next(&items);
    assert_eq!(state.active_path, vec![0]);

    let menus = stack(&items, &state, &metrics(MAX_HEIGHT));
    let outside = Point::new(
        menus[0].bounds.x + menus[0].bounds.width + 50.0,
        menus[0].bounds.y,
    );

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorMoved { position: outside }),
        mouse::Cursor::Available(outside),
    );
    assert_eq!(state.active_path, vec![0]);

    send_event(
        &mut state,
        &items,
        &Event::Mouse(mouse::Event::CursorLeft),
        mouse::Cursor::Unavailable,
    );
    assert_eq!(state.active_path, vec![0]);
}
