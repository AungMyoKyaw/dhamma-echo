use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};

use crate::{
    routes::{LibraryTab, Route},
    state::DhammaApp,
    views::components::{page_title, render_talk_row},
};

pub fn render_library(
    app: &DhammaApp,
    active_tab: LibraryTab,
    cx: &mut Context<DhammaApp>,
) -> impl IntoElement {
    let copy = app.copy();

    let downloaded_talks = app
        .catalogue
        .as_ref()
        .map(|cat| {
            let ids: Vec<i64> = app.downloaded_files.keys().copied().collect();
            cat.get_talks_by_ids(&ids).unwrap_or_default()
        })
        .unwrap_or_default();

    let tabs = [
        (
            LibraryTab::Favorites,
            format!("{} ({})", copy.favorites(), app.favorite_talks.len()),
            "lib-tab-fav",
        ),
        (
            LibraryTab::History,
            format!("{} ({})", copy.history(), app.history_talks.len()),
            "lib-tab-hist",
        ),
        (
            LibraryTab::Downloads,
            format!("{} ({})", copy.downloads(), downloaded_talks.len()),
            "lib-tab-dl",
        ),
    ];

    v_flex()
        .id("library-view")
        .size_full()
        .overflow_y_scroll()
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
                    v_flex().py_8().child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("No favorite talks yet."),
                    )
                } else {
                    v_flex().gap_2().children(
                        app.favorite_talks.iter().enumerate().map(|(i, t)| {
                            render_talk_row(app, t, format!("lib-fav-{i}-{}", t.id), cx)
                        }),
                    )
                }
            }
            LibraryTab::History => {
                if app.history_talks.is_empty() {
                    v_flex().py_8().child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("No listening history yet."),
                    )
                } else {
                    v_flex()
                        .gap_2()
                        .children(app.history_talks.iter().enumerate().map(|(i, t)| {
                            render_talk_row(app, t, format!("lib-hist-{i}-{}", t.id), cx)
                        }))
                }
            }
            LibraryTab::Downloads => {
                if downloaded_talks.is_empty() {
                    v_flex().py_8().child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("No offline downloads yet."),
                    )
                } else {
                    v_flex()
                        .gap_2()
                        .children(downloaded_talks.iter().enumerate().map(|(i, t)| {
                            let tid = t.id;
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().flex_1().child(render_talk_row(
                                    app,
                                    t,
                                    format!("lib-dl-{i}-{tid}"),
                                    cx,
                                )))
                                .child(
                                    Button::new(SharedString::from(format!("lib-dl-del-{tid}")))
                                        .small()
                                        .ghost()
                                        .label("Remove")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.delete_download(tid, cx);
                                        })),
                                )
                        }))
                }
            }
        })
}
