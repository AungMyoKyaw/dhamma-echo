use dhamma_i18n::{format_duration, format_number};
use dhamma_theme::DISPLAY_FONT;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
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

pub fn render_home(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let is_dark = cx.theme().is_dark();
    let is_first_run = app.current_talk.is_none() && app.history_talks.is_empty();

    let stats_line = format!(
        "{} {} · {} {} · {} {} · {} {}",
        format_number(app.summary.total_items, locale),
        copy.talks_unit(),
        format_number(app.summary.teacher_count, locale),
        copy.teachers_unit(),
        format_number(app.summary.collection_count, locale),
        copy.collections_unit(),
        format_number(app.summary.ebook_count, locale),
        copy.ebooks_unit(),
    );

    div()
        .id("home-view")
        .size_full()
        .overflow_y_scrollbar()
        .child(
            v_flex()
                .w_full()
                .max_w(px(1200.))
                .mx_auto()
                .flex_shrink_0()
                .p_6()
                .gap_6()
                .child(
                    v_flex()
                        .gap_2()
                        .child(page_title(copy.nav_home(), cx))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(stats_line),
                        ),
                )
                .when(is_first_run, |col| {
                    col.child(
                        h_flex()
                            .p_5()
                            .gap_4()
                            .items_center()
                            .justify_between()
                            .rounded(px(12.))
                            .bg(bagan.surface)
                            .border_1()
                            .border_color(bagan.gold)
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .font_family(DISPLAY_FONT)
                                            .text_lg()
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .child(copy.welcome_title()),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(copy.welcome_body()),
                                    ),
                            )
                            .child(
                                Button::new("home-welcome-explore")
                                    .primary()
                                    .icon(svg_icon("icons/explore.svg"))
                                    .label(copy.explore_catalogue())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.navigate(Route::Explore, cx);
                                    })),
                            ),
                    )
                })
                .when_some(app.current_talk.clone(), |col, current| {
                    let progress_text = format!(
                        "{} / {}",
                        format_duration(app.position, locale),
                        format_duration(app.duration, locale)
                    );
                    let current_for_play = current.clone();
                    col.child(
                        v_flex()
                            .gap_3()
                            .child(section_heading(copy.continue_listening(), cx))
                            .child(
                                h_flex()
                                    .p_4()
                                    .gap_4()
                                    .items_center()
                                    .justify_between()
                                    .rounded(px(12.))
                                    .bg(bagan.surface)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .when_some(current.teacher_id, |row, tid| {
                                        row.child(teacher_avatar(
                                            tid,
                                            &current.teacher_name,
                                            46.,
                                            is_dark,
                                        ))
                                    })
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_base()
                                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                    .truncate()
                                                    .child(current.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .truncate()
                                                    .child(format!(
                                                        "{} · {}",
                                                        current.teacher_name, progress_text
                                                    )),
                                            ),
                                    )
                                    .child(
                                        Button::new("home-resume-btn")
                                            .primary()
                                            .icon(svg_icon(if app.is_playing {
                                                "icons/pause.svg"
                                            } else {
                                                "icons/play.svg"
                                            }))
                                            .label(if app.is_playing {
                                                copy.pause()
                                            } else {
                                                copy.play()
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                if this.playback.is_some() {
                                                    this.toggle_play_pause(window, cx);
                                                } else {
                                                    this.play_talk(
                                                        current_for_play.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }
                                            })),
                                    ),
                            ),
                    )
                })
                .child(
                    // Featured Teachers
                    v_flex()
                        .gap_3()
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .child(section_heading(copy.featured_teachers(), cx))
                                .child(
                                    Button::new("home-all-teachers")
                                        .small()
                                        .ghost()
                                        .label(copy.all_teachers())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.navigate(Route::Teachers, cx);
                                        })),
                                ),
                        )
                        .child(h_flex().flex_wrap().gap_3().children(
                            app.featured_teachers.iter().map(|teacher| {
                                let tid = teacher.id;
                                let count_label = format!(
                                    "{} {}",
                                    format_number(teacher.talk_count, locale),
                                    copy.talks_unit()
                                );
                                h_flex()
                                    .id(SharedString::from(format!("home-ft-{tid}")))
                                    .flex_1()
                                    .min_w(px(230.))
                                    .max_w(px(340.))
                                    .min_h(px(72.))
                                    .p_3()
                                    .gap_3()
                                    .items_center()
                                    .rounded(px(12.))
                                    .bg(bagan.surface)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(cx.theme().list_hover).border_color(bagan.lacquer)
                                    })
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
                                                    .truncate()
                                                    .child(count_label),
                                            ),
                                    )
                            }),
                        )),
                )
                .when(!app.history_talks.is_empty(), |col| {
                    let recent: Vec<_> = app.history_talks.iter().take(6).collect();
                    let len = recent.len();
                    col.child(
                        v_flex()
                            .gap_3()
                            .child(section_heading(copy.recent_history(), cx))
                            .child(
                                v_flex()
                                    .w_full()
                                    .rounded(px(12.))
                                    .bg(bagan.surface)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .overflow_hidden()
                                    .children(recent.into_iter().enumerate().map(|(i, talk)| {
                                        render_talk_row(
                                            app,
                                            talk,
                                            format!("home-hist-{i}-{}", talk.id),
                                            i + 1 == len,
                                            cx,
                                        )
                                    })),
                            ),
                    )
                }),
        )
}
