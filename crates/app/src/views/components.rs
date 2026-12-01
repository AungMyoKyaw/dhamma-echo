use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use unicode_segmentation::UnicodeSegmentation as _;

use dhamma_catalogue::{Talk, is_featured_teacher};
use dhamma_downloads::DownloadStatus;
use dhamma_i18n::{
    Copy as UiCopy, format_bytes, format_duration, format_number, format_rate, localize_digits,
};
use dhamma_library_state::RepeatMode;
use dhamma_theme::{BaganTokens, DISPLAY_FONT, teacher_portrait_path};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    popover::Popover,
    scroll::ScrollableElement as _,
    slider::Slider,
    spinner::Spinner,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    KeyDownEvent, ObjectFit, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Window, div, img, px,
};

use crate::{
    platform::primary_modifier_label,
    routes::Route,
    state::{DhammaApp, SleepTimer},
};

pub fn svg_icon(path: &'static str) -> Icon {
    Icon::empty().path(path)
}

pub fn section_heading(
    title: impl Into<SharedString>,
    cx: &Context<DhammaApp>,
) -> impl IntoElement {
    div()
        .font_family(DISPLAY_FONT)
        .text_size(px(22.))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(title.into())
}

pub fn page_title(title: impl Into<SharedString>, cx: &Context<DhammaApp>) -> impl IntoElement {
    div()
        .font_family(DISPLAY_FONT)
        .text_size(px(28.))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(title.into())
}

pub fn teacher_avatar(id: i64, name: &str, size_px: f32, is_dark: bool) -> AnyElement {
    let (bg, fg) = BaganTokens::seal_tint(is_dark, id);
    if let Some(portrait_path) = teacher_portrait_path(id) {
        let is_featured = is_featured_teacher(id);
        let bagan = if is_dark {
            BaganTokens::dark()
        } else {
            BaganTokens::light()
        };
        return div()
            .size(px(size_px))
            .flex_shrink_0()
            .rounded_full()
            .overflow_hidden()
            .bg(if is_featured { bagan.gold_soft } else { bg })
            .map(|el| {
                if is_featured {
                    el.border_2().border_color(bagan.gold.opacity(0.65))
                } else {
                    el.border_1().border_color(fg.opacity(0.32))
                }
            })
            .child(
                img(SharedString::from(portrait_path))
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element();
    }

    let mut graphemes = name.split_whitespace().filter_map(|w| {
        w.graphemes(true)
            .find(|g| g.chars().any(|c| c.is_alphabetic()))
    });
    let initials: String = match graphemes.next() {
        Some(first) if !first.is_ascii() => first.to_string(),
        Some(first) => {
            let mut s = first.to_string();
            if let Some(second) = graphemes.next()
                && second.is_ascii()
            {
                s.push_str(second);
            }
            s
        }
        None => String::new(),
    };
    div()
        .size(px(size_px))
        .flex_shrink_0()
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(fg.opacity(0.25))
        .text_color(fg)
        .flex()
        .items_center()
        .justify_center()
        .font_family(DISPLAY_FONT)
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_size(px((size_px * 0.38).max(12.)))
        .child(if initials.is_empty() {
            "D".to_string()
        } else {
            initials
        })
        .into_any_element()
}

pub fn format_badge(
    label: impl Into<SharedString>,
    is_accent: bool,
    bagan: BaganTokens,
) -> impl IntoElement {
    let (bg, fg) = if is_accent {
        (bagan.lacquer_soft, bagan.lacquer)
    } else {
        (bagan.gold_soft, bagan.gold)
    };
    div()
        .px_2()
        .py(px(2.))
        .rounded(px(6.))
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .flex_shrink_0()
        .child(label.into())
}

pub fn render_talk_row(
    app: &DhammaApp,
    talk: &Talk,
    row_id: String,
    is_last: bool,
    cx: &mut Context<DhammaApp>,
) -> AnyElement {
    let bagan = app.bagan(cx);
    let is_current = app.current_talk.as_ref().map(|t| t.id) == Some(talk.id);
    let is_fav = app.favorites.contains(&talk.id);
    let is_downloaded = app.downloaded_files.contains_key(&talk.id);
    let dl_status = app.download_jobs.get(&talk.id).cloned();
    let resume_pair = app.resume_map.get(&talk.id).copied();
    let locale = app.settings.locale;
    let copy = app.copy();

    let talk_for_play = talk.clone();
    let talk_for_row = talk.clone();
    let talk_for_dl = talk.clone();
    let talk_for_ext = talk.clone();
    let talk_id = talk.id;
    let teacher_id = talk.teacher_id;

    let meta_tail = {
        let mut s = String::new();
        if let Some(dur) = &talk.duration {
            s.push_str(" · ");
            s.push_str(&localize_digits(dur, locale));
        }
        if let Some((pos, dur)) = resume_pair
            && pos > 5.0
            && dur > 0.0
        {
            s.push_str(" · ");
            s.push_str(&format_duration(pos, locale));
            s.push_str(" / ");
            s.push_str(&format_duration(dur, locale));
        }
        s
    };

    let fmt_upper = talk.format.to_ascii_uppercase();
    let is_native = talk.is_playable_natively();

    h_flex()
        .id(SharedString::from(row_id.clone()))
        .w_full()
        .h(px(62.))
        .px_3p5()
        .gap_3()
        .items_center()
        .bg(if is_current {
            bagan.lacquer_soft
        } else {
            bagan.surface
        })
        .when(!is_last, |el| {
            el.border_b_1().border_color(cx.theme().border)
        })
        .hover(|s| {
            if is_current {
                s.bg(bagan.lacquer_soft)
            } else {
                s.bg(cx.theme().list_hover)
            }
        })
        .child({
            let is_row_buffering = is_current && app.is_buffering;
            Button::new(SharedString::from(format!("{row_id}-play")))
                .small()
                .map(|b| if is_current { b.primary() } else { b.ghost() })
                .map(|b| {
                    if is_row_buffering {
                        b.child(Spinner::new().small())
                    } else {
                        b.icon(svg_icon(if is_current && app.is_playing {
                            "icons/pause.svg"
                        } else if is_native {
                            "icons/play.svg"
                        } else {
                            "icons/book.svg"
                        }))
                    }
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.current_talk.as_ref().map(|t| t.id) == Some(talk_for_play.id) {
                        this.toggle_play_pause(window, cx);
                    } else {
                        this.play_talk(talk_for_play.clone(), window, cx);
                    }
                }))
        })
        .child(
            v_flex()
                .id(SharedString::from(format!("{row_id}-main")))
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.current_talk.as_ref().map(|t| t.id) == Some(talk_for_row.id) {
                        this.toggle_play_pause(window, cx);
                    } else {
                        this.play_talk(talk_for_row.clone(), window, cx);
                    }
                }))
                .child(
                    div()
                        .text_sm()
                        .font_weight(if is_current {
                            gpui_kit::FontWeight::SEMIBOLD
                        } else {
                            gpui_kit::FontWeight::MEDIUM
                        })
                        .text_color(if is_current {
                            bagan.lacquer
                        } else {
                            cx.theme().foreground
                        })
                        .truncate()
                        .child(talk.title.clone()),
                )
                .child(
                    h_flex()
                        .min_w_0()
                        .items_center()
                        .child(
                            div()
                                .id(SharedString::from(format!("{row_id}-teacher")))
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .when_some(teacher_id, |el, tid| {
                                    el.cursor_pointer()
                                        .hover(|s| s.text_color(bagan.lacquer))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.navigate(Route::TeacherDetail(tid), cx);
                                        }))
                                })
                                .child(talk.teacher_name.clone()),
                        )
                        .when(!meta_tail.is_empty(), |row| {
                            row.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .flex_shrink_0()
                                    .child(meta_tail),
                            )
                        }),
                ),
        )
        .child(
            h_flex()
                .w(px(56.))
                .flex_shrink_0()
                .justify_center()
                .child(format_badge(
                    if fmt_upper.is_empty() {
                        "MEDIA".to_string()
                    } else {
                        fmt_upper
                    },
                    talk.is_video() || talk.is_ebook(),
                    bagan,
                )),
        )
        .when(is_downloaded, |row| {
            row.child(
                div()
                    .px_2()
                    .py(px(2.))
                    .rounded(px(6.))
                    .bg(bagan.sage_soft)
                    .text_color(bagan.sage)
                    .text_xs()
                    .flex_shrink_0()
                    .child(copy.downloaded()),
            )
        })
        .when_some(dl_status, |row, status| match status {
            DownloadStatus::InProgress { downloaded, total } => {
                let pct = total
                    .filter(|&t| t > 0)
                    .map(|t| {
                        localize_digits(&format!("{}%", (downloaded * 100 / t).min(100)), locale)
                    })
                    .unwrap_or_else(|| format_bytes(downloaded, locale));
                row.child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .flex_shrink_0()
                        .child(div().text_xs().text_color(bagan.lacquer).child(pct))
                        .child(
                            Button::new(SharedString::from(format!("{row_id}-dl-cancel")))
                                .xsmall()
                                .ghost()
                                .icon(svg_icon("icons/x.svg"))
                                .tooltip(copy.cancel())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.cancel_download(talk_id, cx);
                                })),
                        ),
                )
            }
            _ => row,
        })
        .child(
            h_flex()
                .w(px(108.))
                .justify_end()
                .gap_1()
                .flex_shrink_0()
                .child(
                    Button::new(SharedString::from(format!("{row_id}-fav")))
                        .small()
                        .ghost()
                        .icon(svg_icon(if is_fav {
                            "icons/heart-filled.svg"
                        } else {
                            "icons/heart.svg"
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_favorite(talk_id, cx);
                        })),
                )
                .when(is_native, |actions| {
                    actions.child(
                        Button::new(SharedString::from(format!("{row_id}-queue")))
                            .small()
                            .ghost()
                            .icon(svg_icon("icons/queue.svg"))
                            .tooltip(copy.queue())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.enqueue_talk(talk_id, window, cx);
                            })),
                    )
                })
                .when(talk.is_downloadable() && !is_downloaded, |actions| {
                    actions.child(
                        Button::new(SharedString::from(format!("{row_id}-dl")))
                            .small()
                            .ghost()
                            .icon(svg_icon("icons/download.svg"))
                            .tooltip(copy.download())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_download(&talk_for_dl, window, cx);
                            })),
                    )
                })
                .when(!is_native, |actions| {
                    actions.child(
                        Button::new(SharedString::from(format!("{row_id}-ext")))
                            .small()
                            .ghost()
                            .label(copy.open_external())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_talk_externally(&talk_for_ext, window, cx);
                            })),
                    )
                }),
        )
        .into_any_element()
}

pub fn render_player_bar(app: &DhammaApp, cx: &mut Context<DhammaApp>) -> impl IntoElement {
    let bagan = app.bagan(cx);
    let copy = app.copy();
    let locale = app.settings.locale;
    let is_dark = cx.theme().is_dark();
    let is_video = app
        .current_talk
        .as_ref()
        .map(|t| t.is_video())
        .unwrap_or(false);
    let playback_error = app.playback_error_text();
    let is_initial_buffering = app.is_buffering && app.duration <= 0.0;
    let repeat_mode = app.settings.repeat_mode;
    let repeat_tooltip = match repeat_mode {
        RepeatMode::Off => copy.repeat_off(),
        RepeatMode::One => copy.repeat_one(),
        RepeatMode::All => copy.repeat_all(),
    };
    let sleep_label = match app.sleep_timer {
        SleepTimer::Off => String::new(),
        SleepTimer::EndOfTalk => copy.sleep_end_of_talk().to_string(),
        SleepTimer::Until(_) => app
            .sleep_timer
            .remaining_minutes()
            .map(|m| copy.sleep_minutes(m))
            .unwrap_or_default(),
    };
    let is_muted = app.settings.muted || app.settings.volume <= 0.01;
    let app_entity_sleep = cx.entity().clone();
    let app_entity_vol = cx.entity().clone();
    let volume_slider = app.volume_slider.clone();

    v_flex()
        .w_full()
        .when_some(playback_error, |col, err| {
            col.child(
                h_flex()
                    .id("player-error-strip")
                    .w_full()
                    .px_4()
                    .py_1p5()
                    .gap_2()
                    .items_center()
                    .bg(bagan.danger_soft)
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .id("player-error-text")
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(bagan.danger)
                            .truncate()
                            .child(err),
                    )
                    .child(
                        Button::new("player-retry")
                            .xsmall()
                            .ghost()
                            .label(copy.retry())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.retry_playback(window, cx);
                            })),
                    )
                    .child(
                        Button::new("player-error-dismiss")
                            .xsmall()
                            .ghost()
                            .icon(svg_icon("icons/x.svg"))
                            .tooltip(copy.dismiss())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dismiss_playback_error(cx);
                            })),
                    ),
            )
        })
        .when(
            app.playback_error.is_none() && app.is_connecting_slowly,
            |col| {
                col.child(
                    h_flex()
                        .id("player-slow-strip")
                        .w_full()
                        .px_4()
                        .py_1p5()
                        .gap_2()
                        .items_center()
                        .bg(bagan.gold_soft)
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(Spinner::new().small())
                        .child(
                            div()
                                .id("player-slow-text")
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(bagan.gold)
                                .truncate()
                                .child(copy.connecting_slowly()),
                        )
                        .child(
                            Button::new("player-slow-retry")
                                .xsmall()
                                .ghost()
                                .label(copy.retry())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.retry_playback(window, cx);
                                })),
                        )
                        .child(
                            Button::new("player-slow-cancel")
                                .xsmall()
                                .ghost()
                                .label(copy.cancel())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_loading(cx);
                                })),
                        ),
                )
            },
        )
        .child(
            h_flex()
                .id("player-bar")
                .w_full()
                .h(px(82.))
                .px_4()
                .gap_3()
                .items_center()
                .bg(bagan.surface)
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    // Left: Avatar + Track info + Favorite
                    h_flex()
                        .w(px(268.))
                        .min_w(px(190.))
                        .gap_2p5()
                        .items_center()
                        .when_some(app.current_talk.as_ref(), |row, talk| {
                            row.child(
                                div()
                                    .id("player-avatar")
                                    .flex_shrink_0()
                                    .when_some(talk.teacher_id, |el, tid| {
                                        el.cursor_pointer().on_click(cx.listener(
                                            move |this, _, _, cx| {
                                                this.navigate(Route::TeacherDetail(tid), cx);
                                            },
                                        ))
                                    })
                                    .child(teacher_avatar(
                                        talk.teacher_id.unwrap_or(0),
                                        &talk.teacher_name,
                                        40.,
                                        is_dark,
                                    )),
                            )
                        })
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().foreground)
                                        .truncate()
                                        .child(
                                            app.current_talk
                                                .as_ref()
                                                .map(|t| t.title.clone())
                                                .unwrap_or_else(|| {
                                                    copy.nothing_playing().to_string()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("player-subtitle")
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .when_some(
                                            app.current_talk.as_ref().and_then(|t| t.teacher_id),
                                            |el, tid| {
                                                el.cursor_pointer()
                                                    .hover(|s| s.text_color(bagan.lacquer))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.navigate(
                                                            Route::TeacherDetail(tid),
                                                            cx,
                                                        );
                                                    }))
                                            },
                                        )
                                        .child(
                                            app.current_talk
                                                .as_ref()
                                                .map(|t| t.teacher_name.clone())
                                                .unwrap_or_default(),
                                        ),
                                ),
                        )
                        .when_some(app.current_talk.as_ref().map(|t| t.id), |row, tid| {
                            let is_fav = app.favorites.contains(&tid);
                            row.child(
                                Button::new("player-fav-btn")
                                    .small()
                                    .ghost()
                                    .icon(svg_icon(if is_fav {
                                        "icons/heart-filled.svg"
                                    } else {
                                        "icons/heart.svg"
                                    }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_favorite(tid, cx);
                                    })),
                            )
                        }),
                )
                .child(
                    // Center: Controls + Scrubber
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    Button::new("player-back-15")
                                        .small()
                                        .ghost()
                                        .disabled(app.current_talk.is_none())
                                        .icon(svg_icon("icons/backward15.svg"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.seek_by(-15.0, Some(window), cx);
                                        })),
                                )
                                .child(
                                    Button::new("player-toggle")
                                        .primary()
                                        .disabled(app.current_talk.is_none())
                                        .map(|b| {
                                            if app.is_buffering {
                                                b.child(Spinner::new().small())
                                            } else {
                                                b.icon(svg_icon(if app.is_playing {
                                                    "icons/pause.svg"
                                                } else {
                                                    "icons/play.svg"
                                                }))
                                            }
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_play_pause(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("player-fwd-15")
                                        .small()
                                        .ghost()
                                        .disabled(app.current_talk.is_none())
                                        .icon(svg_icon("icons/forward15.svg"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.seek_by(15.0, Some(window), cx);
                                        })),
                                )
                                .child(
                                    Button::new("player-next")
                                        .small()
                                        .ghost()
                                        .disabled(app.queue_ids.is_empty())
                                        .icon(svg_icon("icons/next.svg"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.play_next_in_queue(window, cx);
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .max_w(px(500.))
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .min_w(px(48.))
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .text_right()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format_duration(app.position, locale)),
                                )
                                .child(if is_initial_buffering {
                                    div()
                                        .id("player-loading-bar")
                                        .flex_1()
                                        .min_w_0()
                                        .px_1()
                                        .h(px(20.))
                                        .flex()
                                        .items_center()
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(4.))
                                                .rounded_full()
                                                .bg(bagan.lacquer_soft)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .w(px(96.))
                                                        .h_full()
                                                        .rounded_full()
                                                        .bg(bagan.lacquer),
                                                ),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .px_1()
                                        .child(
                                            Slider::new(&app.scrubber)
                                                .accessibility_label("Seek playback"),
                                        )
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .min_w(px(48.))
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_initial_buffering {
                                            copy.connecting().to_string()
                                        } else {
                                            format_duration(app.duration, locale)
                                        }),
                                ),
                        ),
                )
                .child(
                    // Right: Repeat, Sleep Timer, Volume, Speed, Video, Queue Sheet
                    h_flex()
                        .gap_1()
                        .items_center()
                        .flex_shrink_0()
                        .child(
                            Button::new("player-repeat")
                                .small()
                                .map(|b| {
                                    if repeat_mode != RepeatMode::Off {
                                        b.primary()
                                    } else {
                                        b.ghost()
                                    }
                                })
                                .icon(svg_icon(if repeat_mode == RepeatMode::One {
                                    "icons/repeat-1.svg"
                                } else {
                                    "icons/repeat.svg"
                                }))
                                .tooltip(repeat_tooltip)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cycle_repeat_mode(cx);
                                })),
                        )
                        .child(
                            Popover::new("player-sleep-popover")
                                .anchor(Anchor::BottomRight)
                                .trigger(
                                    Button::new("player-sleep-btn")
                                        .small()
                                        .map(|b| {
                                            if app.sleep_timer != SleepTimer::Off {
                                                b.primary()
                                            } else {
                                                b.ghost()
                                            }
                                        })
                                        .icon(svg_icon("icons/moon.svg"))
                                        .label(sleep_label)
                                        .tooltip(copy.sleep_timer()),
                                )
                                .content(move |_, _, cx| {
                                    let app_for_off = app_entity_sleep.clone();
                                    let app_for_15 = app_entity_sleep.clone();
                                    let app_for_30 = app_entity_sleep.clone();
                                    let app_for_60 = app_entity_sleep.clone();
                                    let app_for_end = app_entity_sleep.clone();
                                    let current_timer = app_entity_sleep.read(cx).sleep_timer;
                                    let c = app_entity_sleep.read(cx).copy();

                                    v_flex()
                                        .w(px(170.))
                                        .gap_1()
                                        .child(
                                            div()
                                                .px_2()
                                                .py_1()
                                                .text_xs()
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(cx.theme().muted_foreground)
                                                .child(c.sleep_timer()),
                                        )
                                        .child(
                                            Button::new("sleep-opt-off")
                                                .small()
                                                .w_full()
                                                .justify_start()
                                                .map(|b| {
                                                    if current_timer == SleepTimer::Off {
                                                        b.primary()
                                                    } else {
                                                        b.ghost()
                                                    }
                                                })
                                                .label(c.sleep_off())
                                                .on_click(move |_, _, cx| {
                                                    app_for_off.update(cx, |a, cx| {
                                                        a.set_sleep_timer(SleepTimer::Off, cx)
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sleep-opt-15")
                                                .small()
                                                .w_full()
                                                .justify_start()
                                                .ghost()
                                                .label(c.sleep_minutes(15))
                                                .on_click(move |_, _, cx| {
                                                    app_for_15.update(cx, |a, cx| {
                                                        a.set_sleep_timer(
                                                            SleepTimer::Until(
                                                                Instant::now()
                                                                    + Duration::from_secs(15 * 60),
                                                            ),
                                                            cx,
                                                        )
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sleep-opt-30")
                                                .small()
                                                .w_full()
                                                .justify_start()
                                                .ghost()
                                                .label(c.sleep_minutes(30))
                                                .on_click(move |_, _, cx| {
                                                    app_for_30.update(cx, |a, cx| {
                                                        a.set_sleep_timer(
                                                            SleepTimer::Until(
                                                                Instant::now()
                                                                    + Duration::from_secs(30 * 60),
                                                            ),
                                                            cx,
                                                        )
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sleep-opt-60")
                                                .small()
                                                .w_full()
                                                .justify_start()
                                                .ghost()
                                                .label(c.sleep_minutes(60))
                                                .on_click(move |_, _, cx| {
                                                    app_for_60.update(cx, |a, cx| {
                                                        a.set_sleep_timer(
                                                            SleepTimer::Until(
                                                                Instant::now()
                                                                    + Duration::from_secs(60 * 60),
                                                            ),
                                                            cx,
                                                        )
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sleep-opt-end")
                                                .small()
                                                .w_full()
                                                .justify_start()
                                                .map(|b| {
                                                    if current_timer == SleepTimer::EndOfTalk {
                                                        b.primary()
                                                    } else {
                                                        b.ghost()
                                                    }
                                                })
                                                .label(c.sleep_end_of_talk())
                                                .on_click(move |_, _, cx| {
                                                    app_for_end.update(cx, |a, cx| {
                                                        a.set_sleep_timer(SleepTimer::EndOfTalk, cx)
                                                    });
                                                }),
                                        )
                                }),
                        )
                        .child(
                            Popover::new("player-vol-popover")
                                .anchor(Anchor::BottomRight)
                                .trigger(
                                    Button::new("player-vol-btn")
                                        .small()
                                        .ghost()
                                        .icon(svg_icon(if is_muted {
                                            "icons/volume-x.svg"
                                        } else {
                                            "icons/volume-2.svg"
                                        }))
                                        .tooltip(copy.volume()),
                                )
                                .content(move |_, _, cx| {
                                    let app_mute = app_entity_vol.clone();
                                    let muted = app_entity_vol.read(cx).settings.muted;
                                    let vol_pct = (app_entity_vol.read(cx).settings.volume * 100.0)
                                        .round()
                                        as i64;
                                    let c = app_entity_vol.read(cx).copy();
                                    let loc = app_entity_vol.read(cx).settings.locale;

                                    v_flex()
                                        .w(px(190.))
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(c.volume()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(localize_digits(
                                                            &format!("{vol_pct}%"),
                                                            loc,
                                                        )),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    Button::new("vol-mute-toggle")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(svg_icon(if muted {
                                                            "icons/volume-x.svg"
                                                        } else {
                                                            "icons/volume-2.svg"
                                                        }))
                                                        .tooltip(if muted {
                                                            c.unmute()
                                                        } else {
                                                            c.mute()
                                                        })
                                                        .on_click(move |_, _, cx| {
                                                            app_mute.update(cx, |a, cx| {
                                                                a.toggle_mute(cx)
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    div().flex_1().child(
                                                        Slider::new(&volume_slider)
                                                            .accessibility_label("Volume"),
                                                    ),
                                                ),
                                        )
                                }),
                        )
                        .child(
                            Button::new("player-rate")
                                .small()
                                .ghost()
                                .label(format_rate(app.settings.playback_rate, locale))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.cycle_playback_rate(cx)),
                                ),
                        )
                        .when(is_video, |row| {
                            row.child(
                                Button::new("player-fullscreen")
                                    .small()
                                    .ghost()
                                    .icon(svg_icon(if app.video_fullscreen {
                                        "icons/exit-fullscreen.svg"
                                    } else {
                                        "icons/fullscreen.svg"
                                    }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.video_fullscreen = !this.video_fullscreen;
                                        if this.video_fullscreen {
                                            this.video_minimized = false;
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            Button::new("player-queue-btn")
                                .small()
                                .ghost()
                                .icon(svg_icon("icons/queue.svg"))
                                .tooltip(copy.queue())
                                .label(if app.queue_ids.is_empty() {
                                    String::new()
                                } else {
                                    format_number(app.queue_ids.len() as i64, locale)
                                })
                                .on_click(cx.listener(|_, _, window, cx| {
                                    let entity = cx.entity().clone();
                                    open_queue_sheet(entity, window, cx);
                                })),
                        ),
                ),
        )
}

pub fn open_queue_sheet(app_entity: Entity<DhammaApp>, window: &mut Window, cx: &mut App) {
    window.open_sheet(cx, move |sheet, _window, cx| {
        let is_dark = cx.theme().is_dark();
        let queue_talks = app_entity.read(cx).queue_talks.clone();
        let can_undo = !app_entity.read(cx).last_cleared_queue.is_empty();
        let copy = app_entity.read(cx).copy();
        let locale = app_entity.read(cx).settings.locale;
        let app_for_clear = app_entity.clone();
        let app_for_undo = app_entity.clone();

        sheet.title(copy.queue()).child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} {}",
                                    format_number(queue_talks.len() as i64, locale),
                                    copy.queued_unit()
                                )),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .when(queue_talks.is_empty() && can_undo, |row| {
                                    row.child(
                                        Button::new("sheet-undo-clear")
                                            .small()
                                            .primary()
                                            .label(copy.undo())
                                            .on_click(move |_, _, cx| {
                                                app_for_undo
                                                    .update(cx, |a, cx| a.undo_clear_queue(cx));
                                            }),
                                    )
                                })
                                .when(!queue_talks.is_empty(), |row| {
                                    row.child(
                                        Button::new("sheet-clear-queue")
                                            .small()
                                            .ghost()
                                            .label(copy.clear_queue())
                                            .on_click(move |_, window, cx| {
                                                app_for_clear
                                                    .update(cx, |a, cx| a.clear_queue(window, cx));
                                            }),
                                    )
                                }),
                        ),
                )
                .when(queue_talks.is_empty(), |col| {
                    col.child(
                        div()
                            .py_8()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(copy.queue_empty()),
                    )
                })
                .when(!queue_talks.is_empty(), |col| {
                    col.child(
                        div()
                            .id("queue-sheet-scroll")
                            .w_full()
                            .max_h(px(500.))
                            .overflow_y_scrollbar()
                            .child(v_flex().w_full().flex_shrink_0().gap_1().children(
                                queue_talks.into_iter().enumerate().map(|(idx, talk)| {
                                    let app_play = app_entity.clone();
                                    let app_del = app_entity.clone();
                                    let t_clone = talk.clone();
                                    h_flex()
                                        .id(SharedString::from(format!("q-item-{idx}")))
                                        .p_2()
                                        .gap_2p5()
                                        .rounded(px(8.))
                                        .items_center()
                                        .justify_between()
                                        .hover(|s| s.bg(cx.theme().list_hover))
                                        .child(teacher_avatar(
                                            talk.teacher_id.unwrap_or(0),
                                            &talk.teacher_name,
                                            28.,
                                            is_dark,
                                        ))
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .truncate()
                                                        .child(talk.title.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(talk.teacher_name.clone()),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1()
                                                .items_center()
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "q-play-{idx}"
                                                    )))
                                                    .small()
                                                    .ghost()
                                                    .icon(svg_icon("icons/play.svg"))
                                                    .on_click(move |_, window, cx| {
                                                        app_play.update(cx, |a, cx| {
                                                            a.remove_from_queue(idx, cx);
                                                            a.play_talk(
                                                                t_clone.clone(),
                                                                window,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "q-del-{idx}"
                                                    )))
                                                    .small()
                                                    .ghost()
                                                    .icon(svg_icon("icons/x.svg"))
                                                    .on_click(move |_, _, cx| {
                                                        app_del.update(cx, |a, cx| {
                                                            a.remove_from_queue(idx, cx);
                                                        });
                                                    }),
                                                ),
                                        )
                                }),
                            )),
                    )
                }),
        )
    });
}

pub fn open_command_palette_dialog(
    app_entity: Entity<DhammaApp>,
    input: Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) {
    let initial_focus = Cell::new(true);

    window.open_dialog(cx, move |dialog, window, cx| {
        if initial_focus.replace(false) {
            input.read(cx).focus_handle(cx).focus(window, cx);
        }
        let results = app_entity.read(cx).command_results.clone();
        let selected_idx = app_entity.read(cx).command_selected_idx;
        let copy = app_entity.read(cx).copy();
        let is_dark = cx.theme().is_dark();
        let bagan = app_entity.read(cx).bagan(cx);
        let no_results = results.teachers.is_empty()
            && results.collections.is_empty()
            && results.talks.is_empty();
        let app_keys = app_entity.clone();

        let t_count = results.teachers.len().min(4);
        let c_count = results.collections.len().min(4);

        dialog.title(copy.quick_search_hint()).child(
            v_flex()
                .gap_3()
                .w_full()
                .on_key_down(
                    move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                        "down" => {
                            app_keys.update(cx, |a, cx| a.move_command_selection(1, cx));
                        }
                        "up" => {
                            app_keys.update(cx, |a, cx| a.move_command_selection(-1, cx));
                        }
                        "enter" => {
                            let activated = app_keys
                                .update(cx, |a, cx| a.activate_command_selection(window, cx));
                            if activated {
                                window.close_dialog(cx);
                            }
                        }
                        _ => {}
                    },
                )
                .child(Input::new(&input).cleanable(true))
                .when(no_results, |col| {
                    col.child(
                        div()
                            .py_4()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(copy.empty_results()),
                    )
                })
                .when(!no_results, |col| {
                    col.child(
                        div()
                            .id("cmd-palette-scroll")
                            .w_full()
                            .max_h(px(440.))
                            .overflow_y_scrollbar()
                            .child(
                                v_flex()
                                    .w_full()
                                    .flex_shrink_0()
                                    .gap_3()
                                    .when(!results.teachers.is_empty(), |col| {
                                        col.child(
                                            v_flex()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(
                                                            gpui_kit::FontWeight::SEMIBOLD,
                                                        )
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(copy.nav_teachers()),
                                                )
                                                .children(
                                                    results.teachers.iter().take(4).enumerate().map(
                                                        |(i, teacher)| {
                                                            let tid = teacher.id;
                                                            let is_sel = selected_idx == i;
                                                            let app_nav = app_entity.clone();
                                                            h_flex()
                                                                .id(SharedString::from(format!(
                                                                    "cmd-t-{tid}"
                                                                )))
                                                                .w_full()
                                                                .h(px(34.))
                                                                .px_2p5()
                                                                .gap_2()
                                                                .items_center()
                                                                .rounded(px(8.))
                                                                .cursor_pointer()
                                                                .map(|el| {
                                                                    if is_sel {
                                                                        el.bg(bagan.lacquer)
                                                                            .text_color(
                                                                                bagan.on_lacquer,
                                                                            )
                                                                    } else {
                                                                        el.text_color(
                                                                            cx.theme().foreground,
                                                                        )
                                                                        .hover(|s| {
                                                                            s.bg(cx
                                                                                .theme()
                                                                                .list_hover)
                                                                        })
                                                                    }
                                                                })
                                                                .on_click(move |_, window, cx| {
                                                                    app_nav.update(cx, |a, cx| {
                                                                        a.navigate(
                                                                            Route::TeacherDetail(
                                                                                tid,
                                                                            ),
                                                                            cx,
                                                                        )
                                                                    });
                                                                    window.close_dialog(cx);
                                                                })
                                                                .child(teacher_avatar(
                                                                    tid,
                                                                    &teacher.name,
                                                                    22.,
                                                                    is_dark,
                                                                ))
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .min_w_0()
                                                                        .text_sm()
                                                                        .truncate()
                                                                        .child(
                                                                            teacher.name.clone(),
                                                                        ),
                                                                )
                                                        },
                                                    ),
                                                ),
                                        )
                                    })
                                    .when(!results.collections.is_empty(), |col| {
                                        col.child(
                                            v_flex()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(
                                                            gpui_kit::FontWeight::SEMIBOLD,
                                                        )
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(copy.nav_collections()),
                                                )
                                                .children(
                                                    results
                                                        .collections
                                                        .iter()
                                                        .take(4)
                                                        .enumerate()
                                                        .map(|(i, col_item)| {
                                                            let cid = col_item.id;
                                                            let is_sel =
                                                                selected_idx == t_count + i;
                                                            let app_nav = app_entity.clone();
                                                            h_flex()
                                                                .id(SharedString::from(format!(
                                                                    "cmd-c-{cid}"
                                                                )))
                                                                .w_full()
                                                                .h(px(34.))
                                                                .px_2p5()
                                                                .gap_2()
                                                                .items_center()
                                                                .rounded(px(8.))
                                                                .cursor_pointer()
                                                                .map(|el| {
                                                                    if is_sel {
                                                                        el.bg(bagan.lacquer)
                                                                            .text_color(
                                                                                bagan.on_lacquer,
                                                                            )
                                                                    } else {
                                                                        el.text_color(
                                                                            cx.theme().foreground,
                                                                        )
                                                                        .hover(|s| {
                                                                            s.bg(cx
                                                                                .theme()
                                                                                .list_hover)
                                                                        })
                                                                    }
                                                                })
                                                                .on_click(move |_, window, cx| {
                                                                    app_nav.update(cx, |a, cx| {
                                                                        a.navigate(
                                                                            Route::CollectionDetail(
                                                                                cid,
                                                                            ),
                                                                            cx,
                                                                        )
                                                                    });
                                                                    window.close_dialog(cx);
                                                                })
                                                                .child(
                                                                    svg_icon("icons/book.svg")
                                                                        .size(px(14.)),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .min_w_0()
                                                                        .text_sm()
                                                                        .truncate()
                                                                        .child(
                                                                            col_item.name.clone(),
                                                                        ),
                                                                )
                                                        }),
                                                ),
                                        )
                                    })
                                    .when(!results.talks.is_empty(), |col| {
                                        col.child(
                                            v_flex()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(
                                                            gpui_kit::FontWeight::SEMIBOLD,
                                                        )
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(copy.talks_heading()),
                                                )
                                                .children(
                                                    results.talks.iter().take(5).enumerate().map(
                                                        |(i, talk)| {
                                                            let t = talk.clone();
                                                            let is_sel = selected_idx
                                                                == t_count + c_count + i;
                                                            let app_play = app_entity.clone();
                                                            h_flex()
                                                                .id(SharedString::from(format!(
                                                                    "cmd-talk-{}",
                                                                    t.id
                                                                )))
                                                                .w_full()
                                                                .px_2p5()
                                                                .py_1p5()
                                                                .gap_2()
                                                                .items_center()
                                                                .rounded(px(8.))
                                                                .cursor_pointer()
                                                                .map(|el| {
                                                                    if is_sel {
                                                                        el.bg(bagan.lacquer)
                                                                            .text_color(
                                                                                bagan.on_lacquer,
                                                                            )
                                                                    } else {
                                                                        el.hover(|s| {
                                                                            s.bg(cx
                                                                                .theme()
                                                                                .list_hover)
                                                                        })
                                                                    }
                                                                })
                                                                .on_click(move |_, window, cx| {
                                                                    app_play.update(cx, |a, cx| {
                                                                        a.play_talk(
                                                                            t.clone(),
                                                                            window,
                                                                            cx,
                                                                        )
                                                                    });
                                                                    window.close_dialog(cx);
                                                                })
                                                                .child(
                                                                    svg_icon("icons/play.svg")
                                                                        .size(px(14.)),
                                                                )
                                                                .child(
                                                                    v_flex()
                                                                        .flex_1()
                                                                        .min_w_0()
                                                                        .child(
                                                                            div()
                                                                                .text_sm()
                                                                                .truncate()
                                                                                .child(
                                                                                    talk.title
                                                                                        .clone(),
                                                                                ),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .text_color(
                                                                                    if is_sel {
                                                                                        bagan.on_lacquer.opacity(0.8)
                                                                                    } else {
                                                                                        cx.theme().muted_foreground
                                                                                    },
                                                                                )
                                                                                .truncate()
                                                                                .child(
                                                                                    talk.teacher_name
                                                                                        .clone(),
                                                                                ),
                                                                        ),
                                                                )
                                                        },
                                                    ),
                                                ),
                                        )
                                    }),
                            ),
                    )
                }),
        )
    });
}

pub fn open_shortcuts_dialog(copy: UiCopy, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _window, cx| {
        let m = primary_modifier_label();
        let rows = [
            (format!("{m}K"), copy.shortcut_quick_jump()),
            (format!("{m}F"), copy.shortcut_focus_search()),
            ("Space".to_string(), copy.shortcut_play_pause()),
            ("J / L · ← / →".to_string(), copy.shortcut_seek()),
            ("N".to_string(), copy.shortcut_next()),
            ("M".to_string(), copy.shortcut_mute()),
            (format!("{m}Shift+Q"), copy.shortcut_queue()),
            (format!("{m}B"), copy.shortcut_sidebar()),
            (format!("{m},"), copy.shortcut_settings()),
            ("?".to_string(), copy.shortcut_shortcuts()),
        ];
        dialog
            .title(copy.shortcuts())
            .child(v_flex().gap_2().children(rows.into_iter().map(|(k, desc)| {
                h_flex()
                    .justify_between()
                    .items_center()
                    .py_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().foreground)
                            .child(desc),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(cx.theme().muted)
                            .text_xs()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(k),
                    )
            })))
    });
}
