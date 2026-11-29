use dhamma_i18n::{format_duration, format_number};
use dhamma_theme::DISPLAY_FONT;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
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

    let stats_line = format!(
        "{} talks · {} teachers · {} collections · {} eBooks",
        format_number(app.summary.total_items, locale),
        format_number(app.summary.teacher_count, locale),
        format_number(app.summary.collection_count, locale),
        format_number(app.summary.ebook_count, locale),
    );

    v_flex()
        .id("home-view")
        .size_full()
        .overflow_y_scroll()
        .p_6()
        .gap_6()
        .child(
            // Editorial Bagan Manuscript header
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
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .font_family(DISPLAY_FONT)
                                            .text_lg()
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(current.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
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
                                            this.play_talk(current_for_play.clone(), window, cx);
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
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .children(app.featured_teachers.iter().map(|teacher| {
                            let tid = teacher.id;
                            let count_label =
                                format!("{} talks", format_number(teacher.talk_count, locale));
                            h_flex()
                                .id(SharedString::from(format!("home-ft-{tid}")))
                                .w(px(260.))
                                .p_3()
                                .gap_3()
                                .items_center()
                                .rounded(px(12.))
                                .bg(bagan.surface)
                                .border_1()
                                .border_color(cx.theme().border)
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().list_hover).border_color(bagan.lacquer))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate(Route::TeacherDetail(tid), cx);
                                }))
                                .child(teacher_avatar(tid, &teacher.name, 46., is_dark))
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
                                                .child(count_label),
                                        ),
                                )
                        })),
                ),
        )
        .when(!app.history_talks.is_empty(), |col| {
            col.child(
                v_flex()
                    .gap_3()
                    .child(section_heading(copy.recent_history(), cx))
                    .child(
                        v_flex().gap_2().children(
                            app.history_talks
                                .iter()
                                .take(6)
                                .enumerate()
                                .map(|(i, talk)| {
                                    render_talk_row(
                                        app,
                                        talk,
                                        format!("home-hist-{i}-{}", talk.id),
                                        cx,
                                    )
                                }),
                        ),
                    ),
            )
        })
}
