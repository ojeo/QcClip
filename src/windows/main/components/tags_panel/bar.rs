use super::*;
use crate::windows::menu::{
    MenuActionId, MenuIcon, MenuItem, MenuModel, MenuPosition, MenuService,
};
use std::collections::BTreeSet;

pub(super) fn bar_width(preferred: f32, viewport: f32) -> f32 {
    preferred.clamp(80.0, (viewport * 0.35).clamp(80.0, 220.0))
}

impl MainWindow {
    pub(crate) fn clear_bar_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tags_panel_external_host {
            self.tags_search_query.clear();
            return;
        }
        if let Some(input) = self.tags_search_input.clone() {
            if input.focus_handle(cx).is_focused(window) {
                self.focus_handle.focus(window, cx);
            }
            if !self.tags_search_query.is_empty() {
                self.tags_search_query.clear();
                input.update(cx, |input, cx| input.set_value("", window, cx));
            }
        }
    }

    pub(crate) fn collapse_tags_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tags_bar_expanded = false;
        self.clear_bar_search(window, cx);
        cx.notify();
    }

    pub(crate) fn save_tag_pins(&mut self, pins: BTreeSet<String>, cx: &mut Context<Self>) {
        let mut state = crate::state_runtime::state(cx);
        state.main_window.pinned_tag_uuids = pins.clone();
        match crate::state_runtime::set_state(state, cx) {
            Ok(_) => {
                self.pinned_tag_uuids = pins;
                cx.notify();
            }
            Err(error) => tracing::error!("保存固定标签失败：{error}"),
        }
    }

    fn confirm_remove_tag(&mut self, tag: Tag, window: &mut Window, cx: &mut Context<Self>) {
        let translator = i18n::translator(cx);
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            &translator.translate_with_args("main.confirm.delete_tag.title", &[("name", tag.name)]),
            Some(&translator.translate("main.confirm.delete_tag.detail")),
            &[
                gpui::PromptButton::new(translator.translate("main.menu.delete")),
                gpui::PromptButton::cancel(translator.translate("main.form.cancel")),
            ],
            cx,
        );
        let repo = self.tag_repository.clone();
        let id = tag.id;
        cx.spawn(async move |this, cx| {
            if answer.await.unwrap_or(1) != 0 {
                return;
            }
            let result = cx
                .background_spawn(async move { repo.delete_many(&[id]) })
                .await;
            match result {
                Ok(_) => {
                    this.update(cx, |main, cx| main.remove_tags(&[id], cx)).ok();
                }
                Err(error) => tracing::error!("删除标签失败：{error}"),
            }
        })
        .detach();
    }
}

pub(super) fn open_menu(
    main: Entity<MainWindow>,
    tag_id: i64,
    pinned: bool,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    window.prevent_default();
    cx.stop_propagation();
    let Some(anchor) = crate::platform::window::logical_to_physical_desktop(window, event.position)
    else {
        return;
    };
    let translator = i18n::translator(cx);
    let item = |action: &'static str, label: &str, icon: &'static str| {
        MenuItem::action(MenuActionId::new(action), translator.translate(label))
            .with_icon(MenuIcon::svg(icon))
    };
    let menu = MenuModel::new(vec![
        item(
            "pin",
            if pinned {
                "main.tags.unpin"
            } else {
                "main.tags.pin"
            },
            "pin.svg",
        ),
        item("edit", "main.tags.edit", "edit.svg"),
        item("delete", "main.tags.delete", "trash.svg"),
    ]);
    let owner = window.window_handle();
    let position = MenuPosition::new(anchor.x, anchor.y, window.scale_factor());
    MenuService::open_context_menu(
        menu,
        position,
        move |action, cx| {
            let Some(tag) = main
                .read(cx)
                .tags
                .iter()
                .find(|tag| tag.id == tag_id)
                .cloned()
            else {
                return;
            };
            match action.as_str() {
                "pin" => main.update(cx, |this, cx| {
                    let mut pins = this.pinned_tag_uuids.clone();
                    if !pins.remove(&tag.uuid) {
                        pins.insert(tag.uuid);
                    }
                    this.tags_bar_reveal = Some(tag_id);
                    this.save_tag_pins(pins, cx);
                }),
                "edit" => {
                    let repo = main.read(cx).tag_repository.clone();
                    let _ = owner.update(cx, |_, window, cx| {
                        open_tag_form(repo, main.clone(), Some(tag), window, cx)
                    });
                }
                "delete" => {
                    let _ = owner.update(cx, |_, window, cx| {
                        main.update(cx, |this, cx| this.confirm_remove_tag(tag, window, cx))
                    });
                }
                _ => {}
            }
        },
        cx,
    );
}

fn all_button(main: &MainWindow, compact: bool, cx: &Context<MainWindow>) -> impl IntoElement {
    let theme = cx.theme().colors;
    let label = i18n::translator(cx).translate("main.tags.all");
    let active = main.selected_tag_ids.is_empty();
    let color = if active {
        theme.primary
    } else {
        theme.foreground
    };
    h_flex()
        .id("tags-bar-all")
        .debug_selector(|| "tags-bar-all".into())
        .flex_none()
        .h(ui_rem(26.0))
        .rounded_md()
        .justify_center()
        .cursor_pointer()
        .text_color(color)
        .text_size(ui_rem(12.0))
        .when(active, |this| this.bg(theme.primary.opacity(0.14)))
        .hover(|this| this.bg(theme.secondary_hover))
        .when(!compact, |this| this.px(ui_rem(7.0)).child(label.clone()))
        .when(compact, |this| {
            this.w(ui_rem(26.0))
                .child(crate::ui::icon("stack-2", 16.0, color))
                .managed_tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        })
        .on_click(cx.listener(|this, _, _, cx| this.reset_tag_selection(cx)))
}

fn more_button(main: &MainWindow, vertical: bool, cx: &Context<MainWindow>) -> impl IntoElement {
    let theme = cx.theme().colors;
    let expanded = main.tags_bar_expanded;
    let label = i18n::translator(cx).translate(if expanded {
        "main.tags.collapse"
    } else {
        "main.tags.expand"
    });
    let icon = if expanded {
        "chevron-up"
    } else if vertical {
        "dots"
    } else {
        "chevron-down"
    };
    let count = main.selected_tag_ids.len();
    h_flex()
        .id("tags-bar-more")
        .debug_selector(|| "tags-bar-more".into())
        .relative()
        .flex_none()
        .justify_center()
        .h(ui_rem(26.0))
        .min_w(ui_rem(24.0))
        .rounded_md()
        .cursor_pointer()
        .hover(|this| this.bg(theme.secondary_hover))
        .managed_tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .when(count > 0 && vertical, |this| {
            this.child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .rounded_full()
                    .bg(theme.primary)
                    .text_color(theme.primary_foreground)
                    .text_size(ui_rem(9.0))
                    .px(ui_rem(3.0))
                    .child(count.to_string()),
            )
        })
        .when(count > 0 && !vertical, |this| {
            this.child(
                div()
                    .text_size(ui_rem(11.0))
                    .text_color(theme.primary)
                    .child(count.to_string()),
            )
        })
        .child(crate::ui::icon(
            icon,
            16.0,
            if count > 0 || expanded {
                theme.primary
            } else {
                theme.muted_foreground
            },
        ))
        .on_click(cx.listener(|this, _, window, cx| {
            if this.tags_bar_expanded {
                this.collapse_tags_bar(window, cx);
            } else {
                this.tags_bar_expanded = true;
                cx.notify();
            }
        }))
}

// 稳定分组，保留各组内的手动排序，固定操作不改写数据库顺序。
fn ordered_tags<'a>(tags: &'a [Tag], pins: &BTreeSet<String>, query: &str) -> Vec<&'a Tag> {
    let query = query.trim().to_lowercase();
    let mut visible = tags
        .iter()
        .filter(|tag| query.is_empty() || tag.name.to_lowercase().contains(&query))
        .collect::<Vec<_>>();
    if !pins.is_empty() {
        visible.sort_by_key(|tag| !pins.contains(&tag.uuid));
    }
    visible
}

pub(crate) fn render_bar(
    main: &mut MainWindow,
    vertical: bool,
    show_text: bool,
    window: &Window,
    cx: &Context<MainWindow>,
) -> AnyElement {
    let theme = cx.theme().colors;
    let translator = i18n::translator(cx);
    let scale = crate::ui::scale::window_scale(window);
    let viewport = f32::from(window.viewport_size().width) / scale;
    let expanded = main.tags_bar_expanded;
    let text = show_text || expanded;
    let compact = vertical && !text;
    let row = !vertical && !expanded;
    let width = if compact {
        36.0
    } else {
        bar_width(main.tags_bar_width, viewport)
    };
    let width_px = px(width * scale);
    let max_text_width = px(if vertical {
        (width - 50.0).max(12.0)
    } else {
        120.0
    } * scale);
    let searchable = expanded || (vertical && text);
    let query = if searchable {
        main.tags_search_query.as_str()
    } else {
        ""
    };
    let tags = ordered_tags(&main.tags, &main.pinned_tag_uuids, query);
    let status = if main.tags_loading {
        Some("main.tags.loading")
    } else if main.tags_error {
        Some("main.tags.load_error")
    } else if !query.is_empty() && tags.is_empty() {
        Some("main.tags.search_empty")
    } else {
        None
    };
    let scroll = if expanded || !query.is_empty() {
        &main.tags_search_scroll
    } else {
        &main.tags_bar_scroll
    };
    let mut items = Vec::with_capacity(tags.len() + 1);
    let mut ids = Vec::with_capacity(tags.len() + 1);
    let mut previous_pin = false;
    let animate =
        config_runtime::animation_enabled(cx, crate::config::AnimationKind::TagItemReorder);
    for tag in tags {
        let pinned = main.pinned_tag_uuids.contains(&tag.uuid);
        if previous_pin && !pinned {
            items.push(
                div()
                    .flex_none()
                    .bg(theme.border)
                    .when(vertical, |this| this.w_full().h(px(1.0)))
                    .when(!vertical, |this| this.h(ui_rem(16.0)).w(px(1.0)))
                    .into_any_element(),
            );
            ids.push(None);
        }
        previous_pin = pinned;
        if main.tags_bar_reveal == Some(tag.id) && !expanded && query.is_empty() {
            scroll.scroll_to_item(items.len());
            main.tags_bar_reveal = None;
        }
        ids.push(Some(tag.id));
        let chip = tag_chip(
            tag,
            main.selected_tag_ids.contains(&tag.id),
            main.is_tag_drag_source(tag.id),
            ChipStyle::Bar { text, pinned },
            max_text_width,
            window,
            cx,
        )
        .when(vertical && text, |this| this.w_full().h(ui_rem(30.0)))
        .when(!vertical && text, |this| this.h(ui_rem(26.0)));
        items.push(with_tag_reorder_animation(
            chip.into_any_element(),
            tag.id,
            main.tag_reorder_animation.as_ref(),
            animate,
        ));
    }
    let positions = main.tag_chip_positions.clone();
    let tracked = scroll.clone();
    let list = div()
        .flex()
        .min_w_0()
        .min_h_0()
        .gap(ui_rem(if text { 4.0 } else { 2.0 }))
        .when(row, |this| this.items_center().h_full())
        .when(vertical, |this| this.flex_col().items_center().w_full())
        .when(!row && !vertical, |this| {
            this.flex_wrap().content_start().items_center().w_full()
        })
        .on_children_prepainted(move |_, _, _| {
            // GPUI 将受滚动句柄管理的子项边界存放在句柄中，坐标尚未包含滚动偏移。
            let offset = tracked.offset();
            let mut positions = positions.borrow_mut();
            positions.clear();
            for (index, id) in ids.iter().enumerate() {
                if let (Some(id), Some(rect)) = (id, tracked.bounds_for_item(index)) {
                    positions.insert(*id, rect.origin + offset);
                }
            }
        })
        .id("tags-bar-list")
        .flex_1()
        .track_scroll(scroll)
        .when(row, |this| this.overflow_x_scroll())
        .when(!row, |this| this.overflow_y_scroll())
        .children(items)
        .when_some(status, |this, key| {
            this.child(tag_status(&translator.translate(key), theme))
        })
        .when(
            main.tags.is_empty() && status.is_none() && !expanded && (row || compact),
            |this| {
                this.child(action_button(
                    "plus",
                    translator.translate("main.tags.new"),
                    false,
                    24.0,
                    theme,
                    cx,
                ))
            },
        );
    let all = all_button(main, compact, cx);
    let more = more_button(main, vertical, cx);
    let panel = panel_events(
        v_flex()
            .id("tags-bar")
            .debug_selector(|| "tags-bar".into())
            .flex_none()
            .relative()
            .overflow_hidden()
            .border_color(theme.border)
            .bg(theme.secondary.opacity(0.55)),
        cx,
    );
    if vertical {
        let footer = h_flex()
            .w_full()
            .justify_center()
            .flex_none()
            .when(text && !expanded, |this| {
                this.child(action_button(
                    "plus",
                    translator.translate("main.tags.new"),
                    false,
                    23.0,
                    theme,
                    cx,
                ))
                .child(action_button(
                    "bookmark-cog",
                    translator.translate("main.tags.manage"),
                    false,
                    23.0,
                    theme,
                    cx,
                ))
            })
            .child(more);
        return panel
            .w(width_px)
            .h_full()
            .border_r_1()
            .items_center()
            .p(ui_rem(4.0))
            .gap(ui_rem(4.0))
            .when(searchable, |this| {
                this.child(
                    h_flex()
                        .flex_none()
                        .w_full()
                        .child(search_box(main, false, None, window, cx)),
                )
            })
            .child(all)
            .child(list)
            .when(expanded, |this| {
                this.child(panel_actions(main, 21.0, Some(false), cx))
            })
            .child(footer)
            .when(show_text, |this| {
                this.child(resize_handle(main, width_px, scale, cx))
            })
            .into_any_element();
    }
    let header = h_flex()
        .flex_none()
        .w_full()
        .h(ui_rem(if text { 34.0 } else { 32.0 }))
        .gap(ui_rem(4.0));
    let panel = panel.w_full().px(ui_rem(5.0)).border_b_1();
    if !expanded {
        return panel
            .child(
                header
                    .child(all)
                    .child(
                        h_flex()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .child(list)
                            .child(scroll_fade(scroll, scale, theme.secondary)),
                    )
                    .child(more),
            )
            .into_any_element();
    }
    let expanded_bar = panel
        .h(relative(0.30))
        .min_h(ui_rem(92.0))
        .max_h(ui_rem(220.0))
        .child(
            header
                .child(all)
                .child(search_box(main, false, None, window, cx))
                .child(more),
        )
        .child(list)
        .child(panel_actions(main, 24.0, None, cx));
    if panel_animation_enabled(cx) {
        expanded_bar
            .with_animation(
                "tags-bar-expand",
                Animation::new(Duration::from_millis(150)).with_easing(gpui::ease_in_out),
                |this, delta| this.opacity(0.65 + 0.35 * delta),
            )
            .into_any_element()
    } else {
        expanded_bar.into_any_element()
    }
}
