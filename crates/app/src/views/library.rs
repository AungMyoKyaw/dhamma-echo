use dhamma_downloads::DownloadStatus;
use dhamma_i18n::{format_bytes, format_number, localize_digits};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, px,
};

use crate::{
    routes::{LibraryTab, Route},
    state::DhammaApp,
    views::components::{page_title, render_talk_row, section_heading, svg_icon},
};

pub fn render_library(
    app: &DhammaApp,
    active_tab: LibraryTab,
    cx: &mut Context<DhammaApp>,
) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let downloaded_talks = &app.downloaded_talks;

    let active_jobs: Vec<(i64, DownloadStatus)> = app
        .download_jobs
        .iter()
        .filter(|(_, s)| {
            matches!(
                s,
                DownloadStatus::InProgress { .. } | DownloadStatus::Failed { .. }
            )
        })
        .map(|(id, s)| (*id, s.clone()))
        .collect();

    let tabs = [
        (
            LibraryTab::Favorites,
            format!(
                "{} ({})",
                copy.favorites(),
                format_number(app.favorite_talks.len() as i64, locale)
            ),
            "lib-tab-fav",
        ),
        (
            LibraryTab::History,
            format!(
                "{} ({})",
                copy.history(),
                format_number(app.history_talks.len() as i64, locale)
            ),
            "lib-tab-hist",
        ),
        (
            LibraryTab::Downloads,
            format!(
                "{} ({})",
                copy.downloads(),
                format_number(downloaded_talks.len() as i64, locale)
            ),
            "lib-tab-dl",
        ),
    ];

    div()
        .id("library-view")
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
                .child(page_title(copy.nav_library(), cx))
                .child(
                    h_flex()
                        .gap_2()
                        .children(tabs.into_iter().map(|(tab, label, id)| {
                            let is_active = tab == active_tab;
                            Button::new(id)
                                .small()
                                .map(|b| if is_active { b.primary() } else { b.ghost() })
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate(Route::Library(tab), cx);
                                }))
                        })),
                )
                .child(match active_tab {
                    LibraryTab::Favorites => {
                        if app.favorite_talks.is_empty() {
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
                                        .child(copy.no_favorites()),
                                )
                                .child(
                                    Button::new("lib-fav-explore")
                                        .small()
                                        .ghost()
                                        .label(copy.browse_explore())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.navigate(Route::Explore, cx);
                                        })),
                                )
                        } else {
                            let len = app.favorite_talks.len();
                            v_flex()
                                .w_full()
                                .rounded(px(12.))
                                .bg(bagan.surface)
                                .border_1()
                                .border_color(cx.theme().border)
                                .overflow_hidden()
                                .children(app.favorite_talks.iter().enumerate().map(|(i, t)| {
                                    render_talk_row(
                                        app,
                                        t,
                                        format!("lib-fav-{i}-{}", t.id),
                                        i + 1 == len,
                                        cx,
                                    )
                                }))
                        }
                    }
                    LibraryTab::History => {
                        if app.history_talks.is_empty() {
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
                                        .child(copy.no_history()),
                                )
                                .child(
                                    Button::new("lib-hist-explore")
                                        .small()
                                        .ghost()
                                        .label(copy.browse_explore())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.navigate(Route::Explore, cx);
                                        })),
                                )
                        } else {
                            let len = app.history_talks.len();
                            v_flex()
                                .w_full()
                                .rounded(px(12.))
                                .bg(bagan.surface)
                                .border_1()
                                .border_color(cx.theme().border)
                                .overflow_hidden()
                                .children(app.history_talks.iter().enumerate().map(|(i, t)| {
                                    render_talk_row(
                                        app,
                                        t,
                                        format!("lib-hist-{i}-{}", t.id),
                                        i + 1 == len,
                                        cx,
                                    )
                                }))
                        }
                    }
                    LibraryTab::Downloads => v_flex()
                        .gap_4()
                        .when(!active_jobs.is_empty(), |col| {
                            col.child(
                                v_flex()
                                    .gap_2()
                                    .child(section_heading(copy.active_downloads(), cx))
                                    .child(
                                        v_flex()
                                            .rounded(px(12.))
                                            .bg(bagan.surface)
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .overflow_hidden()
                                            .children(active_jobs.into_iter().map(
                                                |(tid, status)| {
                                                    let title = app
                                                        .active_download_talks
                                                        .get(&tid)
                                                        .map(|t| t.title.clone())
                                                        .unwrap_or_else(|| format!("Talk #{tid}"));
                                                    let status_text = match &status {
                                                        DownloadStatus::InProgress {
                                                            downloaded,
                                                            total,
                                                        } => total
                                                            .filter(|&t| t > 0)
                                                            .map(|t| {
                                                                localize_digits(
                                                                    &format!(
                                                                        "{}%",
                                                                        (downloaded * 100 / t)
                                                                            .min(100)
                                                                    ),
                                                                    locale,
                                                                )
                                                            })
                                                            .unwrap_or_else(|| {
                                                                format_bytes(*downloaded, locale)
                                                            }),
                                                        DownloadStatus::Failed { message } => {
                                                            format!(
                                                                "{}: {message}",
                                                                copy.download_failed()
                                                            )
                                                        }
                                                        _ => String::new(),
                                                    };
                                                    let is_failed = matches!(
                                                        status,
                                                        DownloadStatus::Failed { .. }
                                                    );
                                                    h_flex()
                                                        .px_3p5()
                                                        .py_2p5()
                                                        .gap_3()
                                                        .items_center()
                                                        .justify_between()
                                                        .border_b_1()
                                                        .border_color(cx.theme().border)
                                                        .child(
                                                            v_flex()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .text_sm()
                                                                        .truncate()
                                                                        .child(title),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(if is_failed {
                                                                            bagan.danger
                                                                        } else {
                                                                            bagan.lacquer
                                                                        })
                                                                        .truncate()
                                                                        .child(status_text),
                                                                ),
                                                        )
                                                        .child(
                                                            Button::new(SharedString::from(
                                                                format!("lib-dl-cancel-{tid}"),
                                                            ))
                                                            .xsmall()
                                                            .ghost()
                                                            .icon(svg_icon("icons/x.svg"))
                                                            .label(copy.cancel())
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.cancel_download(tid, cx);
                                                                },
                                                            )),
                                                        )
                                                },
                                            )),
                                    ),
                            )
                        })
                        .child(if downloaded_talks.is_empty() {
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
                                        .child(copy.no_downloads()),
                                )
                                .child(
                                    Button::new("lib-dl-explore")
                                        .small()
                                        .ghost()
                                        .label(copy.browse_explore())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.navigate(Route::Explore, cx);
                                        })),
                                )
                        } else {
                            let len = downloaded_talks.len();
                            v_flex()
                                .w_full()
                                .rounded(px(12.))
                                .bg(bagan.surface)
                                .border_1()
                                .border_color(cx.theme().border)
                                .overflow_hidden()
                                .children(downloaded_talks.iter().enumerate().map(|(i, t)| {
                                    let tid = t.id;
                                    let confirming = app.confirm_delete_download_id == Some(tid);
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .when(i + 1 < len, |el| {
                                            el.border_b_1().border_color(cx.theme().border)
                                        })
                                        .child(div().flex_1().min_w_0().child(render_talk_row(
                                            app,
                                            t,
                                            format!("lib-dl-{i}-{tid}"),
                                            true,
                                            cx,
                                        )))
                                        .child(
                                            div().pr_3().child(
                                                Button::new(SharedString::from(format!(
                                                    "lib-dl-del-{tid}"
                                                )))
                                                .xsmall()
                                                .map(|b| {
                                                    if confirming { b.primary() } else { b.ghost() }
                                                })
                                                .label(if confirming {
                                                    copy.confirm_remove()
                                                } else {
                                                    copy.remove()
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.request_delete_download(
                                                            tid, window, cx,
                                                        );
                                                    },
                                                )),
                                            ),
                                        )
                                }))
                        }),
                }),
        )
}
