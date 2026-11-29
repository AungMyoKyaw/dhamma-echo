use dhamma_i18n::format_number;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::{
    routes::Route,
    state::DhammaApp,
    views::components::{page_title, render_talk_row, svg_icon},
};

pub fn render_collections(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);

    v_flex()
        .id("collections-view")
        .size_full()
        .overflow_y_scroll()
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
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .children(app.collections.iter().map(|col_item| {
                    let cid = col_item.id;
                    v_flex()
                        .id(SharedString::from(format!("col-card-{cid}")))
                        .w(px(290.))
                        .p_4()
                        .gap_2()
                        .rounded(px(12.))
                        .bg(bagan.surface)
                        .border_1()
                        .border_color(cx.theme().border)
                        .cursor_pointer()
                        .hover(|s| s.bg(cx.theme().list_hover).border_color(bagan.lacquer))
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
                                    "{} · {} talks",
                                    col_item.teacher_name,
                                    format_number(col_item.talk_count, locale)
                                )),
                        )
                })),
        )
}

pub fn render_collection_detail(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;

    let Some(detail) = app.active_collection.clone() else {
        return v_flex()
            .p_6()
            .child(div().child("Collection not found."))
            .into_any_element();
    };
    let tracks_for_play = detail.tracks.clone();
    let tracks_for_dl = detail.tracks.clone();

    v_flex()
        .id("collection-detail-view")
        .size_full()
        .overflow_y_scroll()
        .p_6()
        .gap_5()
        .child(
            Button::new("col-back")
                .small()
                .ghost()
                .icon(svg_icon("icons/chevron-left.svg"))
                .label(copy.back())
                .on_click(cx.listener(|this, _, _, cx| this.navigate_back(cx))),
        )
        .child(
            h_flex()
                .justify_between()
                .items_end()
                .gap_4()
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
                                    "{} · {} tracks",
                                    detail.teacher_name,
                                    format_number(detail.talk_count, locale)
                                )),
                        ),
                )
                .child(
                    h_flex()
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
            v_flex().gap_2().children(
                detail
                    .tracks
                    .iter()
                    .enumerate()
                    .map(|(i, t)| render_talk_row(app, t, format!("cd-t-{i}-{}", t.id), cx)),
            ),
        )
        .into_any_element()
}
