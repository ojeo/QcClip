use super::*;
use crate::config::TagsBarLayout::{Horizontal, Vertical};

#[gpui::test]
fn tags_bar_layouts_filter_without_covering_either_pane(cx: &mut gpui::TestAppContext) {
    let fixture = Fixture::new(cx);
    let first = fixture.tags.create("电话", "#123456").unwrap();
    let second = fixture.tags.create("地址", "#ff8822").unwrap();
    fixture.main.update(cx, |main, cx| {
        main.refresh_tags(cx);
        main.save_tag_pins([first.uuid.clone()].into(), cx);
    });
    cx.run_until_parked();
    let window = fixture.open_window(cx);
    let mut visual = gpui::VisualTestContext::from_window(window, cx);
    for (layout, text) in [
        (Horizontal, true),
        (Horizontal, false),
        (Vertical, true),
        (Vertical, false),
    ] {
        cx.update(|cx| {
            let mut config = crate::config_runtime::clipboard_config(cx);
            config.tags_bar_pinned = true;
            config.tags_bar_layout = layout;
            config.tags_bar_show_text = text;
            crate::config_runtime::set_clipboard_config(config, cx).unwrap();
        });
        draw_window(window, cx);
        let bar = visual.debug_bounds("tags-bar").unwrap();
        let start = fixture.main.read_with(cx, |main, _| {
            assert!(main.tags_button_bounds.is_none() && !main.tags_panel_open);
            let pane = main.split_content_bounds.unwrap();
            let chips = main.tag_chip_positions.borrow();
            let a = chips[&first.id];
            let b = chips[&second.id];
            if layout == Vertical {
                assert!(
                    bar.right() <= pane.left() && a.y < b.y,
                    "{bar:?} {pane:?} {a:?} {b:?}"
                );
                if !text {
                    assert!(bar.size.width <= px(38.0));
                }
            } else {
                assert!(
                    bar.bottom() <= pane.top() && a.x < b.x,
                    "{bar:?} {pane:?} {a:?} {b:?}"
                );
            }
            a + gpui::point(px(12.0), px(12.0))
        });
        visual.simulate_click(start, Modifiers::default());
        draw_window(window, cx);
        assert!(
            fixture
                .main
                .read_with(cx, |main, _| main.selected_tag_ids.contains(&first.id))
        );
        let more = visual.debug_bounds("tags-bar-more").unwrap().center();
        visual.simulate_click(more, Modifiers::default());
        draw_window(window, cx);
        let expanded = visual.debug_bounds("tags-bar").unwrap();
        fixture.main.read_with(cx, |main, _| {
            assert!(main.tags_bar_expanded);
            let pane = main.split_content_bounds.unwrap();
            if layout == Horizontal {
                assert!(expanded.size.height > bar.size.height && expanded.bottom() <= pane.top());
            } else {
                assert!(expanded.right() <= pane.left());
            }
        });
        let all = visual.debug_bounds("tags-bar-all").unwrap().center();
        visual.simulate_click(all, Modifiers::default());
        draw_window(window, cx);
        assert!(
            fixture
                .main
                .read_with(cx, |main, _| main.selected_tag_ids.is_empty())
        );
    }
    cx.update(|cx| {
        let mut config = crate::config_runtime::clipboard_config(cx);
        config.tags_bar_pinned = false;
        crate::config_runtime::set_clipboard_config(config, cx).unwrap();
    });
    draw_window(window, cx);
    assert!(visual.debug_bounds("tags-bar").is_none());
    assert!(
        fixture
            .main
            .read_with(cx, |main, _| main.tags_button_bounds.is_some()
                && !main.tags_panel_open)
    );
}

#[gpui::test]
fn tags_bar_scrolling_search_and_single_select(cx: &mut gpui::TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.change_layout(
        ClipboardListLayout::Single,
        ClipboardWindowPosition::MouseCenter,
        cx,
    );
    let tags = (0..40)
        .map(|index| {
            fixture
                .tags
                .create(&format!("标签编号{index:02}"), "#427ccc")
                .unwrap()
        })
        .collect::<Vec<_>>();
    cx.update(|cx| {
        let mut config = crate::config_runtime::clipboard_config(cx);
        config.tags_bar_pinned = true;
        config.tags_bar_show_text = false;
        config.tags_multi_select = false;
        crate::config_runtime::set_clipboard_config(config, cx).unwrap();
    });
    fixture.main.update(cx, |main, cx| main.refresh_tags(cx));
    cx.run_until_parked();
    let window = fixture.open_window(cx);
    let mut visual = gpui::VisualTestContext::from_window(window, cx);
    visual.simulate_resize(gpui::size(px(360.0), px(560.0)));
    draw_window(window, cx);
    let scroll = fixture
        .main
        .read_with(cx, |main, _| main.tags_bar_scroll.clone());
    assert!(scroll.max_offset().x > px(0.0));
    visual.simulate_event(gpui::ScrollEvent {
        position: scroll.bounds().center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-40.0))),
        ..Default::default()
    });
    draw_window(window, cx);
    assert!(scroll.offset().x < px(0.0));
    let more = visual.debug_bounds("tags-bar-more").unwrap().center();
    visual.simulate_click(more, Modifiers::default());
    draw_window(window, cx);
    let input = fixture
        .main
        .read_with(cx, |main, _| main.tags_search_input.clone().unwrap());
    cx.update_window(window, |_, window, cx| {
        input.update(cx, |state, cx| {
            // set_value 用于程序回填，默认不会产生用户输入的 Change 事件。
            state.set_value("编号00", window, cx);
            cx.emit(gpui_component::input::InputEvent::Change);
        })
    })
    .unwrap();
    cx.run_until_parked();
    draw_window(window, cx);
    let target = fixture.main.read_with(cx, |main, _| {
        let positions = main.tag_chip_positions.borrow();
        assert_eq!(positions.len(), 1);
        positions[&tags[0].id] + gpui::point(px(12.0), px(12.0))
    });
    visual.simulate_click(target, Modifiers::default());
    draw_window(window, cx);
    fixture.main.read_with(cx, |main, _| {
        assert!(!main.tags_bar_expanded && main.tags_search_query.is_empty());
        assert!(main.selected_tag_ids.contains(&tags[0].id));
        assert!(main.tags_bar_scroll.bounds().contains(
            &(main.tag_chip_positions.borrow()[&tags[0].id] + gpui::point(px(12.0), px(12.0)))
        ));
    });
    let more = visual.debug_bounds("tags-bar-more").unwrap().center();
    visual.simulate_click(more, Modifiers::default());
    draw_window(window, cx);
    cx.update(|cx| {
        crate::windows::main::dispatch_session_shortcut(
            crate::config::SessionShortcutId::HideWindow,
            cx,
        )
    });
    draw_window(window, cx);
    assert!(fixture.main.read_with(cx, |main, _| !main.tags_bar_expanded
        && main.selected_tag_ids.contains(&tags[0].id)));
}
