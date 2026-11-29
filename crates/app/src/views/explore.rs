use dhamma_catalogue::MediaKind;
use dhamma_i18n::format_number;
use gpui_kit::base::v_virtual_list;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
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
    let total_label = format!(
        "{} / {}",
        format_number(app.explore_items.len() as i64, locale),
        format_number(app.explore_total, locale)
    );
    let can_load_more = (app.explore_items.len() as i64) < app.explore_total;
    let item_sizes = app.item_sizes_for_explore();
    let active_kind = app.explore_kind;
    let active_lang = app.explore_language.clone();
    let lang_pills: [(Option<&'static str>, &'static str, &'static str); 3] = [
        (None, copy.filter_all(), "explore-lang-all"),
        (Some("my"), "မြန်မာ", "explore-lang-my"),
        (Some("en"), "English", "explore-lang-en"),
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
        .p_6()
        .gap_4()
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
            h_flex()
                .gap_1()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .mr_1()
                        .child(copy.language()),
                )
                .children(lang_pills.into_iter().map(|(lang_code, label, id)| {
                    let is_active = active_lang.as_deref() == lang_code;
                    let lang_owned = lang_code.map(str::to_string);
                    Button::new(id)
                        .xsmall()
                        .map(|b| if is_active { b.primary() } else { b.ghost() })
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_explore_language(lang_owned.clone(), cx);
                        }))
                })),
        )
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    div().flex_1().child(
                        Input::new(&app.explore_input)
                            .prefix(svg_icon("icons/search.svg"))
                            .cleanable(true),
                    ),
                )
                .child(h_flex().gap_1().children(filter_pills.into_iter().map(
                    |(kind, label, id)| {
                        let is_active = active_kind == kind;
                        Button::new(id)
                            .small()
                            .map(|b| if is_active { b.primary() } else { b.ghost() })
                            .label(label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_explore_kind(kind, cx);
                            }))
                    },
                ))),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .when(app.explore_items.is_empty(), |box_el| {
                    box_el.child(
                        div()
                            .py_12()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(copy.empty_results()),
                    )
                })
                .when(!app.explore_items.is_empty(), |box_el| {
                    box_el.child(
                        v_virtual_list(
                            cx.entity().clone(),
                            "explore-virtual-list",
                            item_sizes,
                            |view, range, _window, cx| {
                                range
                                    .filter_map(|idx| {
                                        let talk = view.explore_items.get(idx)?.clone();
                                        Some(div().pb(px(4.)).w_full().child(render_talk_row(
                                            view,
                                            &talk,
                                            format!("exp-{idx}-{}", talk.id),
                                            cx,
                                        )))
                                    })
                                    .collect()
                            },
                        )
                        .track_scroll(&app.explore_scroll)
                        .size_full(),
                    )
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
