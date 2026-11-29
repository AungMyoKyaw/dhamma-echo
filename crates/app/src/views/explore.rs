use dhamma_catalogue::MediaKind;
use dhamma_i18n::format_number;
use gpui_kit::base::v_virtual_list;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    spinner::Spinner,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, px,
};

use crate::{
    state::DhammaApp,
    views::components::{page_title, render_talk_row, svg_icon},
};

pub fn render_explore(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let total_label = format!(
        "{} / {}",
        format_number(app.explore_items.len() as i64, locale),
        format_number(app.explore_total, locale)
    );
    let can_load_more = (app.explore_items.len() as i64) < app.explore_total;
    let item_sizes = app.item_sizes_for_explore();
    let active_kind = app.explore_kind;
    let active_lang = app.explore_language.clone();
    let has_filters = app.has_active_explore_filters(cx);
    let query_text = app.explore_input.read(cx).value().trim().to_string();
    let total_len = app.explore_items.len();

    let lang_pills: [(Option<&'static str>, &'static str, &'static str); 3] = [
        (None, copy.filter_all(), "explore-lang-all"),
        (Some("myanmar"), "မြန်မာ", "explore-lang-my"),
        (Some("english"), "English", "explore-lang-en"),
    ];

    let filter_pills = [
        (MediaKind::All, copy.filter_all(), "explore-filter-all"),
        (
            MediaKind::Audio,
            copy.filter_audio(),
            "explore-filter-audio",
        ),
        (
            MediaKind::Video,
            copy.filter_video(),
            "explore-filter-video",
        ),
        (
            MediaKind::Ebook,
            copy.filter_ebook(),
            "explore-filter-ebook",
        ),
    ];

    v_flex()
        .id("explore-view")
        .size_full()
        .max_w(px(1200.))
        .mx_auto()
        .p_6()
        .gap_3()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(page_title(copy.nav_explore(), cx))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .when(app.explore_loading, |row| row.child(Spinner::new().small()))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(total_label),
                        ),
                ),
        )
        .child(
            // Row 1: Full-width search input
            Input::new(&app.explore_input)
                .prefix(svg_icon("icons/search.svg"))
                .cleanable(true),
        )
        .child(
            // Row 2: Unified filter strip (MediaKind | Language | Teacher chip | Clear all)
            h_flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(h_flex().gap_1().children(filter_pills.into_iter().map(
                            |(kind, label, id)| {
                                let is_active = active_kind == kind;
                                Button::new(id)
                                    .xsmall()
                                    .map(|b| if is_active { b.primary() } else { b.ghost() })
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_explore_kind(kind, cx);
                                    }))
                            },
                        )))
                        .child(div().w(px(1.)).h(px(16.)).bg(cx.theme().border))
                        .child(h_flex().gap_1().children(lang_pills.into_iter().map(
                            |(lang_code, label, id)| {
                                let is_active = active_lang.as_deref() == lang_code;
                                let lang_owned = lang_code.map(str::to_string);
                                Button::new(id)
                                    .xsmall()
                                    .map(|b| if is_active { b.primary() } else { b.ghost() })
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_explore_language(lang_owned.clone(), cx);
                                    }))
                            },
                        )))
                        .when_some(app.explore_teacher_name.clone(), |row, tname| {
                            row.child(
                                Button::new("explore-clear-teacher")
                                    .xsmall()
                                    .primary()
                                    .icon(svg_icon("icons/x.svg"))
                                    .label(tname)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_explore_teacher(cx);
                                    })),
                            )
                        }),
                )
                .when(has_filters, |row| {
                    row.child(
                        Button::new("explore-clear-all")
                            .xsmall()
                            .ghost()
                            .label(copy.clear_filters())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_explore_filters(window, cx);
                            })),
                    )
                }),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .rounded(px(12.))
                .bg(bagan.surface)
                .border_1()
                .border_color(cx.theme().border)
                .overflow_hidden()
                .when(app.explore_items.is_empty(), |box_el| {
                    box_el.child(
                        v_flex()
                            .p_10()
                            .gap_3()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if query_text.is_empty() {
                                        copy.empty_results().to_string()
                                    } else {
                                        copy.no_results_for(&query_text)
                                    }),
                            )
                            .when(has_filters, |col| {
                                col.child(
                                    Button::new("explore-empty-clear")
                                        .small()
                                        .ghost()
                                        .label(copy.clear_filters())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.clear_explore_filters(window, cx);
                                        })),
                                )
                            }),
                    )
                })
                .when(!app.explore_items.is_empty(), |box_el| {
                    box_el
                        .child(
                            v_virtual_list(
                                cx.entity().clone(),
                                "explore-virtual-list",
                                item_sizes,
                                move |view, range, _window, cx| {
                                    if range.end + 8 >= total_len
                                        && (total_len as i64) < view.explore_total
                                        && !view.explore_loading
                                    {
                                        cx.spawn(async move |this, cx| {
                                            let _ = this.update(cx, |app, cx| {
                                                if (app.explore_items.len() as i64)
                                                    < app.explore_total
                                                    && !app.explore_loading
                                                {
                                                    app.refresh_explore(true, cx);
                                                }
                                            });
                                        })
                                        .detach();
                                    }
                                    range
                                        .filter_map(|idx| {
                                            let talk = view.explore_items.get(idx)?.clone();
                                            Some(render_talk_row(
                                                view,
                                                &talk,
                                                format!("exp-{idx}-{}", talk.id),
                                                idx + 1 == total_len,
                                                cx,
                                            ))
                                        })
                                        .collect()
                                },
                            )
                            .track_scroll(&app.explore_scroll)
                            .size_full(),
                        )
                        .vertical_scrollbar(&app.explore_scroll)
                }),
        )
        .when(can_load_more, |col| {
            col.child(
                h_flex().justify_center().child(
                    Button::new("explore-load-more")
                        .ghost()
                        .label(SharedString::from(copy.load_more()))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_explore(true, cx);
                        })),
                ),
            )
        })
}
