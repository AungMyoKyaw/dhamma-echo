use dhamma_i18n::format_number;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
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
    views::components::{page_title, render_talk_row, section_heading, svg_icon, teacher_avatar},
};

pub fn render_teachers(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let is_dark = cx.theme().is_dark();

    v_flex()
        .id("teachers-view")
        .size_full()
        .overflow_y_scroll()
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
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .children(app.teachers.iter().take(150).map(|teacher| {
                    let tid = teacher.id;
                    let talks_label =
                        format!("{} talks", format_number(teacher.talk_count, locale));
                    h_flex()
                        .id(SharedString::from(format!("teacher-card-{tid}")))
                        .w(px(270.))
                        .p_3()
                        .gap_3()
                        .items_center()
                        .rounded(px(12.))
                        .bg(bagan.surface)
                        .border_1()
                        .border_color(if teacher.is_featured {
                            bagan.gold
                        } else {
                            cx.theme().border
                        })
                        .cursor_pointer()
                        .hover(|s| s.bg(cx.theme().list_hover).border_color(bagan.lacquer))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate(Route::TeacherDetail(tid), cx);
                        }))
                        .child(teacher_avatar(tid, &teacher.name, 44., is_dark))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(teacher.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(talks_label),
                                ),
                        )
                })),
        )
}

pub fn render_teacher_detail(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let is_dark = cx.theme().is_dark();

    let Some(detail) = app.active_teacher.clone() else {
        return v_flex()
            .p_6()
            .child(div().child("Teacher not found."))
            .into_any_element();
    };

    v_flex()
        .id("teacher-detail-view")
        .size_full()
        .overflow_y_scroll()
        .p_6()
        .gap_5()
        .child(
            Button::new("teacher-back")
                .small()
                .ghost()
                .icon(svg_icon("icons/chevron-left.svg"))
                .label(copy.back())
                .on_click(cx.listener(|this, _, _, cx| this.navigate_back(cx))),
        )
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(teacher_avatar(detail.id, &detail.name, 68., is_dark))
                .child(
                    v_flex()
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
                        .child(div().text_xs().text_color(bagan.lacquer).child(format!(
                            "{} talks · {} collections",
                            format_number(detail.talk_count, locale),
                            format_number(detail.collections.len() as i64, locale)
                        ))),
                ),
        )
        .when(!detail.collections.is_empty(), |col| {
            col.child(
                v_flex()
                    .gap_3()
                    .child(section_heading(copy.nav_collections(), cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_3()
                            .children(detail.collections.iter().map(|c| {
                                let cid = c.id;
                                v_flex()
                                    .id(SharedString::from(format!("td-col-{cid}")))
                                    .w(px(260.))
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
                                                "{} talks",
                                                format_number(c.talk_count, locale)
                                            )),
                                    )
                            })),
                    ),
            )
        })
        .when(!detail.top_talks.is_empty(), |col| {
            col.child(
                v_flex().gap_3().child(section_heading("Talks", cx)).child(
                    v_flex().gap_2().children(
                        detail.top_talks.iter().take(60).enumerate().map(|(i, t)| {
                            render_talk_row(app, t, format!("td-t-{i}-{}", t.id), cx)
                        }),
                    ),
                ),
            )
        })
        .into_any_element()
}
