use super::*;
use crate::windows::main::window_visibility::VisibilitySource;

fn enable_restore(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        let mut config = crate::config_runtime::clipboard_config(cx);
        config.restore_clipboard_on_show = true;
        config.clear_tags_on_tab_switch = false;
        crate::config_runtime::set_clipboard_config(config, cx).unwrap();
    });
}

fn show(source: VisibilitySource, cx: &mut gpui::TestAppContext) {
    cx.update(|cx| MainWindowService::prepare_window_shown(source, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn restore_on_show_requires_opt_in_and_an_ordinary_show(cx: &mut gpui::TestAppContext) {
    let fixture = Fixture::new(cx);
    fixture.open_window(cx);
    fixture.main.update(cx, |main, cx| {
        main.select_tab(TabId::Favorites, cx);
        main.selected_tag_ids.insert(10);
    });
    show(VisibilitySource::ExplicitToggle, cx);
    assert_eq!(
        fixture.main.read_with(cx, |main, _| main.active_tab),
        TabId::Favorites
    );
    enable_restore(cx);
    for source in [VisibilitySource::DirectPage, VisibilitySource::Implicit] {
        show(source, cx);
        fixture.main.read_with(cx, |main, _| {
            assert_eq!(main.active_tab, TabId::Favorites);
            assert!(main.selected_tag_ids.contains(&10));
        });
    }
    show(VisibilitySource::ExplicitToggle, cx);
    fixture.main.read_with(cx, |main, cx| {
        assert_eq!(main.active_tab, TabId::Clipboard);
        assert!(main.selected_tag_ids.is_empty());
        let config = crate::config_runtime::clipboard_config(cx);
        assert!(!config.auto_clear_search && !config.auto_scroll_to_top);
        assert!(!config.clear_tags_on_tab_switch);
    });
}

#[gpui::test]
fn restore_on_show_resets_shared_filters_and_keyboard_target(cx: &mut gpui::TestAppContext) {
    let fixture = Fixture::new(cx);
    enable_restore(cx);
    let window = fixture.open_window(cx);
    for layout in [
        ClipboardListLayout::SideBySide,
        ClipboardListLayout::Stacked,
    ] {
        fixture.change_layout(layout, ClipboardWindowPosition::Remember, cx);
        let panes = fixture.panes(cx);
        let ratio = fixture.main.read_with(cx, |main, cx| main.split_ratio(cx));
        fixture.main.update(cx, |main, cx| {
            main.select_tab(TabId::Favorites, cx);
            main.search_query = "无匹配".into();
            main.tags_panel_open = true;
            main.tags_search_query = "标签".into();
            main.tags_match_all = true;
            main.selected_tag_ids.extend([3, 4]);
            main.filters.toggle(FilterId::Image);
            main.filters.toggle(FilterId::Pasted);
            main.refresh_history(cx);
        });
        cx.run_until_parked();
        for pane in &panes {
            assert!(pane.read_with(cx, |pane, _| pane.list_order_ids.is_empty()));
        }
        show(VisibilitySource::ExplicitToggle, cx);
        draw_window(window, cx);
        fixture.main.read_with(cx, |main, cx| {
            assert_eq!(main.active_list_entity(cx), Some(panes[0].clone()));
            assert_eq!(main.split_layout(cx), layout);
            assert_eq!(main.split_ratio(cx), ratio);
            assert!(!main.tags_panel_open && main.tags_search_query.is_empty());
            assert!(main.tags_match_all);
            assert!(
                main.search_input
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .value()
                    .is_empty()
            );
        });
        for (index, pane) in panes.iter().enumerate() {
            pane.read_with(cx, |pane, _| {
                assert_eq!(pane.pane_active, index == 0);
                assert!(pane.search_query.is_empty() && pane.selected_tag_ids.is_empty());
                assert!(pane.filters.active_filters().next().is_none());
                assert_eq!(pane.list_order_ids.len(), [3, 2][index]);
                assert_eq!(pane.selected_item_id, pane.list_order_ids.first().copied());
            });
        }
        cx.update(|cx| {
            crate::windows::main::dispatch_session_shortcut(
                crate::config::SessionShortcutId::SelectNextItem,
                cx,
            )
        });
        panes[0].read_with(cx, |pane, _| {
            assert_eq!(pane.selected_item_id, Some(pane.list_order_ids[1]))
        });
    }
}

#[gpui::test]
fn restore_on_show_single_cancels_search_and_handles_pins_and_empty_history(
    cx: &mut gpui::TestAppContext,
) {
    let fixture = Fixture::new(cx);
    fixture.change_layout(
        ClipboardListLayout::Single,
        ClipboardWindowPosition::Remember,
        cx,
    );
    enable_restore(cx);
    let window = fixture.open_window(cx);
    let pinned = fixture.main.read_with(cx, |main, _| main.list_order_ids[2]);
    fixture.history.set_pinned(pinned, true).unwrap();
    cx.update_window(window, |_, window, cx| {
        fixture.main.update(cx, |main, cx| {
            main.select_tab(TabId::Favorites, cx);
            main.search_input
                .clone()
                .unwrap()
                .update(cx, |input, cx| input.replace_all("无匹配", window, cx));
        });
    })
    .unwrap();
    assert!(
        fixture
            .main
            .read_with(cx, |main, _| main.search_debounce_task.is_some())
    );
    show(VisibilitySource::ExplicitToggle, cx);
    cx.executor().advance_clock(SEARCH_DEBOUNCE_DELAY);
    cx.run_until_parked();
    draw_window(window, cx);
    let generation = fixture.main.update(cx, |main, cx| {
        assert_eq!(main.active_tab, TabId::Clipboard);
        assert!(
            main.search_input
                .as_ref()
                .unwrap()
                .read(cx)
                .value()
                .is_empty()
        );
        assert_eq!(main.selected_item_id, Some(pinned));
        assert_eq!(main.list_order_ids.len(), 3);
        main.selected_item_id = Some(main.list_order_ids[2]);
        main.multi_selected_item_ids = main.list_order_ids[1..].to_vec();
        main.multi_selection_anchor = main.selected_item_id;
        main.list_scroll_handle
            .set_offset(gpui::point(px(0.), px(-100.)));
        main.query_generation
    });
    show(VisibilitySource::ExplicitToggle, cx);
    fixture.main.read_with(cx, |main, _| {
        assert_eq!(main.query_generation, generation);
        assert_eq!(
            main.list_scroll_handle.offset(),
            gpui::point(px(0.), px(0.))
        );
        assert_eq!(main.selected_item_id, Some(pinned));
        assert!(main.multi_selected_item_ids.is_empty() && main.multi_selection_anchor.is_none());
    });
    fixture.history.clear_all().unwrap();
    fixture
        .main
        .update(cx, |main, cx| main.select_tab(TabId::Emoji, cx));
    show(VisibilitySource::ExplicitToggle, cx);
    fixture.main.read_with(cx, |main, _| {
        assert_eq!(main.active_tab, TabId::Clipboard);
        assert!(main.list_order_ids.is_empty() && main.selected_item_id.is_none());
    });
}
