use std::cell::Cell;

use dhamma_catalogue::{FEATURED_TEACHER_IDS, Talk};
use dhamma_downloads::DownloadStatus;
use dhamma_i18n::{format_bytes, format_duration};
use dhamma_theme::{BaganTokens, DISPLAY_FONT};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    slider::Slider,
    spinner::Spinner,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, px,
};

use crate::{platform::primary_modifier_label, routes::Route, state::DhammaApp};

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
    if FEATURED_TEACHER_IDS.contains(&id) {
        return img(format!("teachers/{id}.png"))
            .size(px(size_px))
            .rounded_full()
            .object_fit(gpui_kit::ObjectFit::Cover)
            .into_any_element();
    }
    let (bg, fg) = BaganTokens::seal_tint(is_dark, id);
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    div()
        .size(px(size_px))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .flex()
        .items_center()
        .justify_center()
        .font_family(DISPLAY_FONT)
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_size(px((size_px * 0.36).max(12.)))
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
        .child(label.into())
}

pub fn render_talk_row(
    app: &DhammaApp,
    talk: &Talk,
    row_id: String,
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
    let talk_for_dl = talk.clone();
    let talk_for_ext = talk.clone();
    let talk_id = talk.id;

    let subtitle = {
        let mut parts = vec![talk.teacher_name.clone()];
        if let Some(dur) = &talk.duration {
            parts.push(dur.clone());
        }
        if let Some((pos, dur)) = resume_pair
            && pos > 5.0
            && dur > 0.0
        {
            parts.push(format!(
                "{} / {}",
                format_duration(pos, locale),
                format_duration(dur, locale)
            ));
        }
        parts.join(" · ")
    };

    let fmt_upper = talk.format.to_ascii_uppercase();
    let is_native = talk.is_playable_natively();

    h_flex()
        .id(SharedString::from(row_id.clone()))
        .w_full()
        .h(px(60.))
        .px_3()
        .gap_3()
        .items_center()
        .rounded(px(10.))
        .bg(if is_current {
            bagan.lacquer_soft
        } else {
            bagan.surface
        })
        .border_1()
        .border_color(if is_current {
            bagan.lacquer
        } else {
            cx.theme().border
        })
        .hover(|s| s.bg(cx.theme().list_hover))
        .child(
            Button::new(SharedString::from(format!("{row_id}-play")))
                .small()
                .map(|b| if is_current { b.primary() } else { b.ghost() })
                .icon(svg_icon(if is_current && app.is_playing {
                    "icons/pause.svg"
                } else if is_native {
                    "icons/play.svg"
                } else {
                    "icons/book.svg"
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.current_talk.as_ref().map(|t| t.id) == Some(talk_for_play.id) {
                        this.toggle_play_pause(window, cx);
                    } else {
                        this.play_talk(talk_for_play.clone(), window, cx);
                    }
                })),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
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
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(subtitle),
                ),
        )
        .child(format_badge(
            if fmt_upper.is_empty() {
                "MEDIA".to_string()
            } else {
                fmt_upper
            },
            talk.is_video() || talk.is_ebook(),
            bagan,
        ))
        .when(is_downloaded, |row| {
            row.child(
                div()
                    .px_2()
                    .py(px(2.))
                    .rounded(px(6.))
                    .bg(bagan.sage_soft)
                    .text_color(bagan.sage)
                    .text_xs()
                    .child(copy.downloaded()),
            )
        })
        .when_some(dl_status, |row, status| match status {
            DownloadStatus::InProgress { downloaded, total } => {
                let pct = total
                    .filter(|&t| t > 0)
                    .map(|t| format!("{}%", (downloaded * 100 / t).min(100)))
                    .unwrap_or_else(|| format_bytes(downloaded, locale));
                row.child(div().text_xs().text_color(bagan.lacquer).child(pct))
            }
            _ => row,
        })
        .child(
            h_flex()
                .gap_1()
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
    let is_video = app
        .current_talk
        .as_ref()
        .map(|t| t.is_video())
        .unwrap_or(false);

    h_flex()
        .id("player-bar")
        .w_full()
        .h(px(82.))
        .px_4()
        .gap_4()
        .items_center()
        .bg(bagan.surface)
        .border_t_1()
        .border_color(cx.theme().border)
        .child(
            // Left: Track info + Favorite + Retry
            h_flex()
                .w(px(300.))
                .min_w_0()
                .gap_2()
                .items_center()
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
                                        .unwrap_or_else(|| copy.nothing_playing().to_string()),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .id("player-subtitle")
                                        .text_xs()
                                        .text_color(if app.playback_error.is_some() {
                                            bagan.danger
                                        } else {
                                            cx.theme().muted_foreground
                                        })
                                        .truncate()
                                        .when_some(
                                            app.current_talk.as_ref().and_then(|t| t.teacher_id),
                                            |el, tid| {
                                                el.cursor_pointer().on_click(cx.listener(
                                                    move |this, _, _, cx| {
                                                        this.navigate(
                                                            Route::TeacherDetail(tid),
                                                            cx,
                                                        );
                                                    },
                                                ))
                                            },
                                        )
                                        .child(
                                            app.playback_error
                                                .clone()
                                                .or_else(|| {
                                                    app.current_talk
                                                        .as_ref()
                                                        .map(|t| t.teacher_name.clone())
                                                })
                                                .unwrap_or_default(),
                                        ),
                                )
                                .when(app.playback_error.is_some(), |row| {
                                    row.child(
                                        Button::new("player-retry")
                                            .xsmall()
                                            .ghost()
                                            .label(copy.retry())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.retry_playback(window, cx);
                                            })),
                                    )
                                }),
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
                                .icon(svg_icon("icons/backward15.svg"))
                                .on_click(cx.listener(|this, _, _, cx| this.seek_by(-15.0, cx))),
                        )
                        .child(
                            Button::new("player-toggle")
                                .primary()
                                .icon(svg_icon(if app.is_playing {
                                    "icons/pause.svg"
                                } else {
                                    "icons/play.svg"
                                }))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_play_pause(window, cx);
                                })),
                        )
                        .child(
                            Button::new("player-fwd-15")
                                .small()
                                .ghost()
                                .icon(svg_icon("icons/forward15.svg"))
                                .on_click(cx.listener(|this, _, _, cx| this.seek_by(15.0, cx))),
                        )
                        .when(app.is_buffering, |row| row.child(Spinner::new().small()))
                        .child(
                            Button::new("player-next")
                                .small()
                                .ghost()
                                .icon(svg_icon("icons/next.svg"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.play_next_in_queue(window, cx);
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .max_w(px(520.))
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(46.))
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format_duration(app.position, locale)),
                        )
                        .child(
                            div().flex_1().child(
                                Slider::new(&app.scrubber).accessibility_label("Seek playback"),
                            ),
                        )
                        .child(
                            div()
                                .w(px(46.))
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format_duration(app.duration, locale)),
                        ),
                ),
        )
        .child(
            // Right: Speed, Video Fullscreen, Queue Sheet
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Button::new("player-rate")
                        .small()
                        .ghost()
                        .label(format!("{:.2}x", app.settings.playback_rate))
                        .on_click(cx.listener(|this, _, _, cx| this.cycle_playback_rate(cx))),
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
                                cx.notify();
                            })),
                    )
                })
                .child(
                    Button::new("player-queue-btn")
                        .small()
                        .ghost()
                        .icon(svg_icon("icons/queue.svg"))
                        .label(if app.queue_ids.is_empty() {
                            String::new()
                        } else {
                            app.queue_ids.len().to_string()
                        })
                        .on_click(cx.listener(|_, _, window, cx| {
                            let entity = cx.entity().clone();
                            open_queue_sheet(entity, window, cx);
                        })),
                ),
        )
}

pub fn open_queue_sheet(app_entity: Entity<DhammaApp>, window: &mut Window, cx: &mut App) {
    window.open_sheet(cx, move |sheet, _window, cx| {
        let queue_talks = app_entity.read(cx).queue_talks.clone();
        let copy = app_entity.read(cx).copy();
        let app_for_clear = app_entity.clone();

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
                                .child(format!("{} queued", queue_talks.len())),
                        )
                        .when(!queue_talks.is_empty(), |row| {
                            row.child(
                                Button::new("sheet-clear-queue")
                                    .small()
                                    .ghost()
                                    .label(copy.clear_queue())
                                    .on_click(move |_, _, cx| {
                                        app_for_clear.update(cx, |a, cx| a.clear_queue(cx));
                                    }),
                            )
                        }),
                )
                .when(queue_talks.is_empty(), |col| {
                    col.child(
                        div()
                            .py_8()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("Queue is empty. Add talks from Explore or any Collection."),
                    )
                })
                .children(queue_talks.into_iter().enumerate().map(|(idx, talk)| {
                    let app_play = app_entity.clone();
                    let t_clone = talk.clone();
                    h_flex()
                        .id(SharedString::from(format!("q-item-{idx}")))
                        .p_2()
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .hover(|s| s.bg(cx.theme().list_hover))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_sm().truncate().child(talk.title.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(talk.teacher_name.clone()),
                                ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("q-play-{idx}")))
                                .small()
                                .ghost()
                                .icon(svg_icon("icons/play.svg"))
                                .on_click(move |_, window, cx| {
                                    app_play.update(cx, |a, cx| {
                                        a.play_talk(t_clone.clone(), window, cx)
                                    });
                                }),
                        )
                })),
        )
    });
}

pub fn open_command_palette_dialog(
    app_entity: Entity<DhammaApp>,
    window: &mut Window,
    cx: &mut App,
) {
    let input = app_entity.read(cx).command_input.clone();
    let initial_focus = Cell::new(true);

    window.open_dialog(cx, move |dialog, window, cx| {
        if initial_focus.replace(false) {
            input.read(cx).focus_handle(cx).focus(window, cx);
        }
        let results = app_entity.read(cx).command_results.clone();
        let copy = app_entity.read(cx).copy();

        dialog.title(copy.quick_search_hint()).child(
            v_flex()
                .gap_3()
                .w_full()
                .child(Input::new(&input).cleanable(true))
                .when(!results.teachers.is_empty(), |col| {
                    col.child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(copy.nav_teachers()),
                            )
                            .children(results.teachers.iter().take(4).map(|teacher| {
                                let tid = teacher.id;
                                let app_nav = app_entity.clone();
                                Button::new(SharedString::from(format!("cmd-t-{tid}")))
                                    .ghost()
                                    .label(teacher.name.clone())
                                    .on_click(move |_, window, cx| {
                                        app_nav.update(cx, |a, cx| {
                                            a.navigate(Route::TeacherDetail(tid), cx)
                                        });
                                        window.close_dialog(cx);
                                    })
                            })),
                    )
                })
                .when(!results.collections.is_empty(), |col| {
                    col.child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(copy.nav_collections()),
                            )
                            .children(results.collections.iter().take(4).map(|col_item| {
                                let cid = col_item.id;
                                let app_nav = app_entity.clone();
                                Button::new(SharedString::from(format!("cmd-c-{cid}")))
                                    .ghost()
                                    .label(col_item.name.clone())
                                    .on_click(move |_, window, cx| {
                                        app_nav.update(cx, |a, cx| {
                                            a.navigate(Route::CollectionDetail(cid), cx)
                                        });
                                        window.close_dialog(cx);
                                    })
                            })),
                    )
                })
                .when(!results.talks.is_empty(), |col| {
                    col.child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Talks"),
                            )
                            .children(results.talks.iter().take(5).map(|talk| {
                                let t = talk.clone();
                                let app_play = app_entity.clone();
                                Button::new(SharedString::from(format!("cmd-talk-{}", t.id)))
                                    .ghost()
                                    .label(format!("{} — {}", t.title, t.teacher_name))
                                    .on_click(move |_, window, cx| {
                                        app_play
                                            .update(cx, |a, cx| a.play_talk(t.clone(), window, cx));
                                        window.close_dialog(cx);
                                    })
                            })),
                    )
                }),
        )
    });
}

pub fn open_shortcuts_dialog(app_entity: Entity<DhammaApp>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _window, cx| {
        let copy = app_entity.read(cx).copy();
        let m = primary_modifier_label();
        let rows = [
            (format!("{m}K"), "Quick jump / Command Palette"),
            (format!("{m}F"), "Focus Explore search"),
            ("Space".to_string(), "Play / Pause"),
            ("J / L".to_string(), "Seek backward / forward 15s"),
            ("N".to_string(), "Next track in Up Next"),
            (format!("{m}Shift+Q"), "Open Up Next queue"),
            (format!("{m}B"), "Toggle sidebar"),
            ("?".to_string(), "Show keyboard shortcuts"),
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
