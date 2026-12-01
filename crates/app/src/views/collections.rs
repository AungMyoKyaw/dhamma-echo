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
    state::DhammaApp,
    views::components::{page_title, render_talk_row, svg_icon, teacher_avatar},
};

pub fn render_collections(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let query_text = app.collections_input.read(cx).value().trim().to_string();
    let may_have_more = (app.collections.len() as i64) >= app.collections_limit;

    div()
        .id("collections-view")
        .size_full()
        .overflow_y_scrollbar()
        .child(
            v_flex()
                .w_full()
                .max_w(px(1200.))
                .mx_auto()
                .flex_shrink_0()
                .p_6()
                .gap_4()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(page_title(copy.nav_collections(), cx))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format_number(app.collections.len() as i64, locale)),
                        ),
                )
                .child(
                    Input::new(&app.collections_input)
                        .prefix(svg_icon("icons/search.svg"))
                        .cleanable(true),
                )
                .when(app.collections.is_empty(), |col| {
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
                                        copy.collection_not_found().to_string()
                                    } else {
                                        copy.no_results_for(&query_text)
                                    }),
                            )
                            .when(!query_text.is_empty(), |inner| {
                                inner.child(
                                    Button::new("collections-empty-clear")
                                        .small()
                                        .ghost()
                                        .label(copy.clear_search())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.clear_collections_search(window, cx);
                                        })),
                                )
                            }),
                    )
                })
                .when(!app.collections.is_empty(), |col| {
                    col.child(
                        h_flex()
                            .flex_wrap()
                            .gap_3()
                            .children(app.collections.iter().map(|col_item| {
                                let cid = col_item.id;
                                v_flex()
                                    .id(SharedString::from(format!("col-card-{cid}")))
                                    .flex_1()
                                    .min_w(px(260.))
                                    .max_w(px(380.))
                                    .min_h(px(80.))
                                    .p_4()
                                    .justify_center()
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
                                            .child(col_item.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(format!(
                                                "{} · {} {}",
                                                col_item.teacher_name,
                                                format_number(col_item.talk_count, locale),
                                                copy.talks_unit()
                                            )),
                                    )
                            })),
                    )
                })
                .when(may_have_more, |col| {
                    col.child(
                        h_flex().justify_center().pt_2().child(
                            Button::new("collections-load-more")
                                .ghost()
                                .label(copy.load_more())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.load_more_collections(cx);
                                })),
                        ),
                    )
                }),
        )
}

pub fn render_collection_detail(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);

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

    let Some(detail) = app.active_collection.clone() else {
        return v_flex()
            .p_6()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(copy.collection_not_found()),
            )
            .child(
                Button::new("col-not-found-back")
                    .small()
                    .ghost()
                    .label(copy.nav_collections())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.navigate(Route::Collections, cx);
                    })),
            )
            .into_any_element();
    };
    let is_dark = cx.theme().is_dark();
    let tracks_for_play = detail.tracks.clone();
    let tracks_for_dl = detail.tracks.clone();
    let item_sizes = app.item_sizes_for_collection_detail();
    let total_len = detail.tracks.len();
    let has_tracks = total_len > 0;

    v_flex()
        .id("collection-detail-view")
        .size_full()
        .max_w(px(1200.))
        .mx_auto()
        .p_6()
        .gap_5()
        .child(
            h_flex()
                .justify_between()
                .items_end()
                .gap_4()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_3p5()
                        .child(
                            div()
                                .id("col-detail-teacher-avatar")
                                .flex_shrink_0()
                                .when_some(detail.teacher_id, |el, tid| {
                                    el.cursor_pointer().on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.navigate(Route::TeacherDetail(tid), cx);
                                        },
                                    ))
                                })
                                .child(teacher_avatar(
                                    detail.teacher_id.unwrap_or(0),
                                    &detail.teacher_name,
                                    48.,
                                    is_dark,
                                )),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(page_title(detail.name.clone(), cx))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{} · {} {}",
                                            detail.teacher_name,
                                            format_number(detail.talk_count, locale),
                                            copy.talks_unit()
                                        )),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .gap_2()
                        .child(
                            Button::new("col-play-all")
                                .primary()
                                .icon(svg_icon("icons/play.svg"))
                                .label(copy.play_all())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.play_series(&tracks_for_play, window, cx);
                                })),
                        )
                        .child(
                            Button::new("col-dl-series")
                                .ghost()
                                .icon(svg_icon("icons/download.svg"))
                                .label(copy.download_series())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.download_series(&tracks_for_dl, window, cx);
                                })),
                        ),
                ),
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
                .when(has_tracks, |box_el| {
                    box_el
                        .child(
                            v_virtual_list(
                                cx.entity().clone(),
                                "collection-detail-virtual-list",
                                item_sizes,
                                move |view, range, _window, cx| {
                                    let Some(detail) = view.active_collection.as_ref() else {
                                        return Vec::new();
                                    };
                                    range
                                        .filter_map(|idx| {
                                            let talk = detail.tracks.get(idx)?.clone();
                                            Some(render_talk_row(
                                                view,
                                                &talk,
                                                format!("cd-t-{idx}-{}", talk.id),
                                                idx + 1 == total_len,
                                                cx,
                                            ))
                                        })
                                        .collect()
                                },
                            )
                            .track_scroll(&app.collection_detail_scroll)
                            .size_full(),
                        )
                        .vertical_scrollbar(&app.collection_detail_scroll)
                }),
        )
        .into_any_element()
}
