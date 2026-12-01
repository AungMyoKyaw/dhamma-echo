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
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::{
    routes::Route,
    state::{DhammaApp, TEACHERS_PER_ROW},
    views::components::{page_title, render_talk_row, section_heading, svg_icon, teacher_avatar},
};

pub fn render_teachers(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let query_text = app.teachers_input.read(cx).value().trim().to_string();
    let item_sizes = app.item_sizes_for_teachers();

    v_flex()
        .id("teachers-view")
        .size_full()
        .max_w(px(1200.))
        .mx_auto()
        .p_6()
        .gap_4()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(page_title(copy.nav_teachers(), cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format_number(app.teachers.len() as i64, locale)),
                ),
        )
        .child(
            Input::new(&app.teachers_input)
                .prefix(svg_icon("icons/search.svg"))
                .cleanable(true),
        )
        .when(app.teachers.is_empty(), |col| {
            col.child(
                v_flex()
                    .p_10()
                    .gap_3()
                    .items_center()
                    .rounded(px(12.))
                    .bg(bagan.surface)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(if query_text.is_empty() {
                                copy.teacher_not_found().to_string()
                            } else {
                                copy.no_results_for(&query_text)
                            }),
                    )
                    .when(!query_text.is_empty(), |inner| {
                        inner.child(
                            Button::new("teachers-empty-clear")
                                .small()
                                .ghost()
                                .label(copy.clear_search())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_teachers_search(window, cx);
                                })),
                        )
                    }),
            )
        })
        .when(!app.teachers.is_empty(), |col| {
            col.child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        v_virtual_list(
                            cx.entity().clone(),
                            "teachers-virtual-list",
                            item_sizes,
                            move |view, range, _window, cx| {
                                let row_copy = view.copy();
                                let row_locale = view.settings.locale;
                                let row_bagan = view.bagan(cx);
                                let row_is_dark = cx.theme().is_dark();
                                range
                                    .map(|row_idx| {
                                        let start = row_idx * TEACHERS_PER_ROW;
                                        let end =
                                            (start + TEACHERS_PER_ROW).min(view.teachers.len());
                                        let count = end.saturating_sub(start);
                                        let mut row = h_flex()
                                            .id(SharedString::from(format!(
                                                "teachers-row-{row_idx}"
                                            )))
                                            .w_full()
                                            .h(px(84.))
                                            .pb_3()
                                            .gap_3();
                                        for teacher in &view.teachers[start..end] {
                                            let tid = teacher.id;
                                            let talks_label = format!(
                                                "{} {}",
                                                format_number(teacher.talk_count, row_locale),
                                                row_copy.talks_unit()
                                            );
                                            row = row.child(
                                                h_flex()
                                                    .id(SharedString::from(format!(
                                                        "teacher-card-{tid}"
                                                    )))
                                                    .flex_1()
                                                    .min_w_0()
                                                    .h(px(72.))
                                                    .p_3()
                                                    .gap_3()
                                                    .items_center()
                                                    .rounded(px(12.))
                                                    .bg(row_bagan.surface)
                                                    .border_1()
                                                    .border_color(if teacher.is_featured {
                                                        row_bagan.gold
                                                    } else {
                                                        cx.theme().border
                                                    })
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(cx.theme().list_hover)
                                                            .border_color(row_bagan.lacquer)
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.navigate(Route::TeacherDetail(tid), cx);
                                                    }))
                                                    .child(teacher_avatar(
                                                        tid,
                                                        &teacher.name,
                                                        44.,
                                                        row_is_dark,
                                                    ))
                                                    .child(
                                                        v_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap(px(2.))
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .font_weight(
                                                                        gpui_kit::FontWeight::SEMIBOLD,
                                                                    )
                                                                    .truncate()
                                                                    .child(teacher.name.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(
                                                                        cx.theme().muted_foreground,
                                                                    )
                                                                    .truncate()
                                                                    .child(talks_label),
                                                            ),
                                                    ),
                                            );
                                        }
                                        for _ in count..TEACHERS_PER_ROW {
                                            row = row.child(div().flex_1().min_w_0());
                                        }
                                        row
                                    })
                                    .collect()
                            },
                        )
                        .track_scroll(&app.teachers_scroll)
                        .size_full(),
                    )
                    .vertical_scrollbar(&app.teachers_scroll),
            )
        })
}

pub fn render_teacher_detail(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let is_dark = cx.theme().is_dark();

    if app.detail_loading {
        return v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .child(Spinner::new())
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(copy.loading()),
            )
            .into_any_element();
    }

    let Some(detail) = app.active_teacher.clone() else {
        return v_flex()
            .p_6()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(copy.teacher_not_found()),
            )
            .child(
                Button::new("teacher-not-found-back")
                    .small()
                    .ghost()
                    .label(copy.nav_teachers())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.navigate(Route::Teachers, cx);
                    })),
            )
            .into_any_element();
    };

    let tracks_for_play = detail.top_talks.clone();
    let tracks_for_dl = detail.top_talks.clone();
    let tid_for_explore = detail.id;
    let tname_for_explore = detail.name.clone();
    let shown_talks: Vec<_> = detail.top_talks.iter().take(60).collect();
    let shown_len = shown_talks.len();
    let has_more_in_explore = detail.talk_count > shown_len as i64;

    div()
        .id("teacher-detail-view")
        .size_full()
        .overflow_y_scrollbar()
        .child(
            v_flex()
                .w_full()
                .max_w(px(1200.))
                .mx_auto()
                .flex_shrink_0()
                .p_6()
                .gap_5()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_4()
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_4()
                                .items_center()
                                .child(teacher_avatar(detail.id, &detail.name, 68., is_dark))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .child(page_title(detail.name.clone(), cx))
                                        .when_some(detail.title.clone(), |col, title| {
                                            col.child(
                                                div()
                                                    .text_sm()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(title),
                                            )
                                        })
                                        .child(div().text_xs().text_color(bagan.lacquer).child(
                                            format!(
                                                "{} {} · {} {}",
                                                format_number(detail.talk_count, locale),
                                                copy.talks_unit(),
                                                format_number(
                                                    detail.collections.len() as i64,
                                                    locale
                                                ),
                                                copy.collections_unit(),
                                            ),
                                        )),
                                ),
                        )
                        .when(!detail.top_talks.is_empty(), |row| {
                            row.child(
                                h_flex()
                                    .flex_shrink_0()
                                    .gap_2()
                                    .child(
                                        Button::new("teacher-play-all")
                                            .primary()
                                            .icon(svg_icon("icons/play.svg"))
                                            .label(copy.play_all())
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.play_series(&tracks_for_play, window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("teacher-dl-series")
                                            .ghost()
                                            .icon(svg_icon("icons/download.svg"))
                                            .label(copy.download_series())
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.download_series(&tracks_for_dl, window, cx);
                                            })),
                                    ),
                            )
                        }),
                )
                .when(!detail.collections.is_empty(), |col| {
                    col.child(
                        v_flex()
                            .gap_3()
                            .child(section_heading(copy.nav_collections(), cx))
                            .child(h_flex().flex_wrap().gap_3().children(
                                detail.collections.iter().map(|c| {
                                    let cid = c.id;
                                    v_flex()
                                        .id(SharedString::from(format!("td-col-{cid}")))
                                        .flex_1()
                                        .min_w(px(240.))
                                        .max_w(px(360.))
                                        .p_3()
                                        .gap_1()
                                        .rounded(px(12.))
                                        .bg(bagan.surface)
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .cursor_pointer()
                                        .hover(|s| {
                                            s.bg(cx.theme().list_hover).border_color(bagan.lacquer)
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.navigate(Route::CollectionDetail(cid), cx);
                                        }))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .truncate()
                                                .child(c.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!(
                                                    "{} {}",
                                                    format_number(c.talk_count, locale),
                                                    copy.talks_unit()
                                                )),
                                        )
                                }),
                            )),
                    )
                })
                .when(!shown_talks.is_empty(), |col| {
                    col.child(
                        v_flex()
                            .gap_3()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(section_heading(copy.talks_heading(), cx))
                                    .when(has_more_in_explore, |row| {
                                        let name_clone = tname_for_explore.clone();
                                        row.child(
                                            Button::new("teacher-view-all-explore")
                                                .small()
                                                .ghost()
                                                .label(copy.view_all_in_explore())
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.open_teacher_in_explore(
                                                            tid_for_explore,
                                                            name_clone.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                        )
                                    }),
                            )
                            .child(
                                v_flex()
                                    .w_full()
                                    .rounded(px(12.))
                                    .bg(bagan.surface)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .overflow_hidden()
                                    .children(shown_talks.into_iter().enumerate().map(|(i, t)| {
                                        render_talk_row(
                                            app,
                                            t,
                                            format!("td-t-{i}-{}", t.id),
                                            i + 1 == shown_len,
                                            cx,
                                        )
                                    })),
                            ),
                    )
                }),
        )
        .into_any_element()
}
