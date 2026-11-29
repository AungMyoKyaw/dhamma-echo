use dhamma_i18n::{Locale, format_bytes, format_number, format_rate};
use dhamma_library_state::ThemePreference;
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
    state::DhammaApp,
    views::components::{open_shortcuts_dialog, page_title, section_heading, svg_icon},
};

pub fn render_settings(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let copy = app.copy();
    let locale = app.settings.locale;
    let bagan = app.bagan(cx);
    let storage_bytes = app.offline_storage_bytes();
    let download_count = app.downloaded_files.len() as i64;

    let theme_choices = [
        (
            ThemePreference::System,
            copy.theme_system(),
            "set-theme-sys",
        ),
        (
            ThemePreference::Light,
            copy.theme_light(),
            "set-theme-light",
        ),
        (ThemePreference::Dark, copy.theme_dark(), "set-theme-dark"),
    ];

    let rates: [f32; 6] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
    let page_sizes: [i64; 4] = [25, 50, 100, 200];

    div()
        .id("settings-view")
        .size_full()
        .overflow_y_scrollbar()
        .child(
            v_flex()
                .w_full()
                .max_w(px(760.))
                .mx_auto()
                .flex_shrink_0()
                .p_6()
                .gap_5()
                .child(page_title(copy.nav_settings(), cx))
                .child(
                    // Appearance
                    v_flex()
                        .p_4()
                        .gap_3()
                        .rounded(px(12.))
                        .bg(bagan.surface)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(section_heading(copy.appearance(), cx))
                        .child(h_flex().gap_2().children(theme_choices.into_iter().map(
                            |(pref, label, id)| {
                                let active = app.settings.theme == pref;
                                Button::new(id)
                                    .small()
                                    .map(|b| if active { b.primary() } else { b.ghost() })
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.set_theme(pref, window, cx);
                                    }))
                            },
                        ))),
                )
                .child(
                    // Language
                    v_flex()
                        .p_4()
                        .gap_3()
                        .rounded(px(12.))
                        .bg(bagan.surface)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(section_heading(copy.language(), cx))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("set-lang-en")
                                        .small()
                                        .map(|b| {
                                            if app.settings.locale == Locale::EnUs {
                                                b.primary()
                                            } else {
                                                b.ghost()
                                            }
                                        })
                                        .label(Locale::EnUs.display_name())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.set_locale(Locale::EnUs, window, cx)
                                        })),
                                )
                                .child(
                                    Button::new("set-lang-my")
                                        .small()
                                        .map(|b| {
                                            if app.settings.locale == Locale::MyMm {
                                                b.primary()
                                            } else {
                                                b.ghost()
                                            }
                                        })
                                        .label(Locale::MyMm.display_name())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.set_locale(Locale::MyMm, window, cx)
                                        })),
                                ),
                        ),
                )
                .child(
                    // Playback defaults
                    v_flex()
                        .p_4()
                        .gap_3()
                        .rounded(px(12.))
                        .bg(bagan.surface)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(section_heading(copy.playback(), cx))
                        .child(h_flex().flex_wrap().gap_2().children(rates.into_iter().map(
                            |rate| {
                                let active = (app.settings.playback_rate - rate).abs() < 0.01;
                                Button::new(SharedString::from(format!("set-rate-{rate}")))
                                    .small()
                                    .map(|b| if active { b.primary() } else { b.ghost() })
                                    .label(format_rate(rate, locale))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_playback_rate(rate, cx);
                                    }))
                            },
                        )))
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(copy.page_size_label()),
                                )
                                .children(page_sizes.into_iter().map(|limit| {
                                    let active = app.settings.browse_limit == limit;
                                    Button::new(SharedString::from(format!("set-limit-{limit}")))
                                        .small()
                                        .map(|b| if active { b.primary() } else { b.ghost() })
                                        .label(format_number(limit, locale))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_browse_limit(limit, cx);
                                        }))
                                })),
                        ),
                )
                .child(
                    // Offline Storage & Data
                    v_flex()
                        .p_4()
                        .gap_3()
                        .rounded(px(12.))
                        .bg(bagan.surface)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(section_heading(copy.offline_storage(), cx))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} {} · {}",
                                    format_number(download_count, locale),
                                    copy.talks_unit(),
                                    format_bytes(storage_bytes, locale)
                                )),
                        )
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    Button::new("set-reveal-downloads")
                                        .small()
                                        .ghost()
                                        .icon(svg_icon("icons/folder-open.svg"))
                                        .label(copy.reveal_in_finder())
                                        .on_click(cx.listener(|this, _, _, _| {
                                            this.reveal_downloads_folder();
                                        })),
                                )
                                .when(!app.history.is_empty(), |row| {
                                    let confirming = app.confirm_clear_history;
                                    row.child(
                                        Button::new("set-clear-history")
                                            .small()
                                            .map(
                                                |b| {
                                                    if confirming { b.primary() } else { b.ghost() }
                                                },
                                            )
                                            .label(if confirming {
                                                copy.confirm_clear()
                                            } else {
                                                copy.clear_history()
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.request_clear_history(window, cx);
                                            })),
                                    )
                                }),
                        ),
                )
                .child(
                    // Privacy & Shortcuts
                    v_flex()
                        .p_4()
                        .gap_3()
                        .rounded(px(12.))
                        .bg(bagan.sage_soft)
                        .border_1()
                        .border_color(bagan.sage)
                        .child(section_heading(copy.privacy(), cx))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().foreground)
                                .child(copy.privacy_body()),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .justify_between()
                                .child(
                                    Button::new("set-shortcuts-btn")
                                        .small()
                                        .ghost()
                                        .label(copy.shortcuts())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            open_shortcuts_dialog(this.copy(), window, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(copy.version_label(env!("CARGO_PKG_VERSION"))),
                                ),
                        ),
                ),
        )
}
