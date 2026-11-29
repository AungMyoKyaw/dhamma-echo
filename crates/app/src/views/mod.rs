pub mod collections;
pub mod components;
pub mod explore;
pub mod home;
pub mod library;
pub mod settings;
pub mod teachers;

use dhamma_library_state::ThemePreference;
use dhamma_theme::DISPLAY_FONT;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
    div, img, px, rgb,
};

use crate::{
    actions::*,
    platform::primary_modifier_label,
    routes::{LibraryTab, Route},
    state::DhammaApp,
    views::{
        collections::{render_collection_detail, render_collections},
        components::{
            open_command_palette_dialog, open_queue_sheet, open_shortcuts_dialog,
            render_player_bar, svg_icon,
        },
        explore::render_explore,
        home::render_home,
        library::render_library,
        settings::render_settings,
        teachers::{render_teacher_detail, render_teachers},
    },
};

impl Render for DhammaApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let copy = self.copy();
        let active_nav = self.route.nav_section();
        let collapsed = self.ui.sidebar_collapsed;
        let is_video_active = self
            .current_talk
            .as_ref()
            .map(|t| t.is_video())
            .unwrap_or(false)
            && self.playback.is_some();

        let nav_items = [
            (Route::Home, copy.nav_home(), "icons/home.svg", "nav-home"),
            (
                Route::Explore,
                copy.nav_explore(),
                "icons/explore.svg",
                "nav-explore",
            ),
            (
                Route::Teachers,
                copy.nav_teachers(),
                "icons/teachers.svg",
                "nav-teachers",
            ),
            (
                Route::Collections,
                copy.nav_collections(),
                "icons/book.svg",
                "nav-collections",
            ),
            (
                Route::Library(LibraryTab::Favorites),
                copy.nav_library(),
                "icons/library.svg",
                "nav-library",
            ),
            (
                Route::Settings,
                copy.nav_settings(),
                "icons/settings.svg",
                "nav-settings",
            ),
        ];

        v_flex()
            .id("dhamma-root")
            .key_context("DhammaEcho")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &TogglePlayPause, window, cx| {
                this.toggle_play_pause(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SeekBack15, _, cx| {
                this.seek_by(-15.0, cx);
            }))
            .on_action(cx.listener(|this, _: &SeekForward15, _, cx| {
                this.seek_by(15.0, cx);
            }))
            .on_action(cx.listener(|this, _: &NextTrack, window, cx| {
                this.play_next_in_queue(window, cx);
            }))
            .on_action(cx.listener(|_, _: &OpenCommandPalette, window, cx| {
                open_command_palette_dialog(cx.entity().clone(), window, cx);
            }))
            .on_action(cx.listener(|_, _: &ToggleQueue, window, cx| {
                open_queue_sheet(cx.entity().clone(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.navigate(Route::Explore, cx);
                this.explore_input
                    .read(cx)
                    .focus_handle(cx)
                    .focus(window, cx);
            }))
            .on_action(cx.listener(|_, _: &OpenShortcuts, window, cx| {
                open_shortcuts_dialog(cx.entity().clone(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleFullscreenVideo, _, cx| {
                this.video_fullscreen = !this.video_fullscreen;
                cx.notify();
            }))
            .when(!self.video_fullscreen, |root| {
                let is_dark = cx.theme().is_dark();
                let can_back = !self.route_history.is_empty();
                let route_label = match self.route {
                    Route::Home => copy.nav_home(),
                    Route::Explore => copy.nav_explore(),
                    Route::Teachers | Route::TeacherDetail(_) => copy.nav_teachers(),
                    Route::Collections | Route::CollectionDetail(_) => copy.nav_collections(),
                    Route::Library(_) => copy.nav_library(),
                    Route::Settings => copy.nav_settings(),
                };
                root.child(
                    TitleBar::new().child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .pr_2()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .when(can_back, |row| {
                                        row.child(
                                            Button::new("titlebar-back")
                                                .xsmall()
                                                .ghost()
                                                .icon(svg_icon("icons/chevron-left.svg"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.navigate_back(cx);
                                                })),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                                            .text_color(cx.theme().muted_foreground)
                                            .child(route_label),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        Button::new("titlebar-theme-toggle")
                                            .xsmall()
                                            .ghost()
                                            .label(if is_dark { "Light" } else { "Dark" })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                let next = if is_dark {
                                                    ThemePreference::Light
                                                } else {
                                                    ThemePreference::Dark
                                                };
                                                this.set_theme(next, window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("titlebar-shortcuts")
                                            .xsmall()
                                            .ghost()
                                            .label("?")
                                            .on_click(cx.listener(|_, _, window, cx| {
                                                open_shortcuts_dialog(
                                                    cx.entity().clone(),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    ),
                )
            })
            .child(
                // Top workspace region: Sidebar + Main Canvas
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(!self.video_fullscreen, |row| {
                        row.child(
                            v_flex()
                                .id("app-sidebar")
                                .w(if collapsed { px(72.) } else { px(236.) })
                                .h_full()
                                .p_3()
                                .gap_3()
                                .bg(cx.theme().sidebar)
                                .border_r_1()
                                .border_color(cx.theme().sidebar_border)
                                .child(
                                    h_flex().items_center().justify_between().px_1().child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .child(img("logo.png").size(px(28.)).rounded(px(7.)))
                                            .when(!collapsed, |brand| {
                                                brand.child(
                                                    div()
                                                        .id("app-brand-title")
                                                        .role(Role::Heading)
                                                        .test_support()
                                                        .aria_label(copy.app_name())
                                                        .font_family(DISPLAY_FONT)
                                                        .text_base()
                                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                        .child(copy.app_name()),
                                                )
                                            }),
                                    ),
                                )
                                .when(!collapsed, |sb| {
                                    sb.child(
                                        Button::new("sidebar-quick-jump")
                                            .small()
                                            .ghost()
                                            .icon(svg_icon("icons/search.svg"))
                                            .label(format!(
                                                "{} ({}K)",
                                                copy.quick_search_hint(),
                                                primary_modifier_label()
                                            ))
                                            .on_click(cx.listener(|_, _, window, cx| {
                                                open_command_palette_dialog(
                                                    cx.entity().clone(),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    )
                                })
                                .child(v_flex().flex_1().gap_1().children(
                                    nav_items.into_iter().map(|(route, label, icon_path, id)| {
                                        let is_active = active_nav == route;
                                        Button::new(id)
                                            .w_full()
                                            .justify_start()
                                            .map(
                                                |b| if is_active { b.primary() } else { b.ghost() },
                                            )
                                            .icon(svg_icon(icon_path))
                                            .when(!collapsed, |b| {
                                                b.label(SharedString::from(label))
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.navigate(route, cx);
                                            }))
                                    }),
                                ))
                                .child(
                                    Button::new("sidebar-collapse-btn")
                                        .small()
                                        .ghost()
                                        .icon(svg_icon(if collapsed {
                                            "icons/chevron-right.svg"
                                        } else {
                                            "icons/chevron-left.svg"
                                        }))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_sidebar(cx);
                                        })),
                                ),
                        )
                    })
                    .child(
                        // Main content area (or Fullscreen Video Stage)
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .when_some(self.startup_error.clone(), |col, err| {
                                col.child(
                                    div()
                                        .m_4()
                                        .p_4()
                                        .rounded(px(10.))
                                        .bg(cx.theme().danger)
                                        .text_color(cx.theme().danger_foreground)
                                        .child(err),
                                )
                            })
                            .when(is_video_active, |col| {
                                col.child(self.render_video_stage(cx))
                            })
                            .when(!self.video_fullscreen, |col| {
                                col.child(div().flex_1().min_h_0().w_full().child(
                                    match self.route {
                                        Route::Home => render_home(self, cx).into_any_element(),
                                        Route::Explore => {
                                            render_explore(self, cx).into_any_element()
                                        }
                                        Route::Teachers => {
                                            render_teachers(self, cx).into_any_element()
                                        }
                                        Route::TeacherDetail(_) => {
                                            render_teacher_detail(self, cx).into_any_element()
                                        }
                                        Route::Collections => {
                                            render_collections(self, cx).into_any_element()
                                        }
                                        Route::CollectionDetail(_) => {
                                            render_collection_detail(self, cx).into_any_element()
                                        }
                                        Route::Library(tab) => {
                                            render_library(self, tab, cx).into_any_element()
                                        }
                                        Route::Settings => {
                                            render_settings(self, cx).into_any_element()
                                        }
                                    },
                                ))
                            }),
                    ),
            )
            .child(render_player_bar(self, cx))
    }
}

impl DhammaApp {
    fn render_video_stage(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let stage_h = if self.video_fullscreen {
            px(560.)
        } else {
            px(300.)
        };
        let title = self
            .current_talk
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_default();

        v_flex()
            .w_full()
            .map(|el| {
                if self.video_fullscreen {
                    el.flex_1()
                } else {
                    el.h(stage_h)
                }
            })
            .bg(rgb(0x000000))
            .text_color(rgb(0xFFFFFF))
            .relative()
            .items_center()
            .justify_center()
            .child({
                #[cfg(target_os = "macos")]
                {
                    if let Some(frame) = self.latest_video_frame.clone() {
                        gpui_kit::surface(frame).size_full().into_any_element()
                    } else {
                        div()
                            .text_sm()
                            .text_color(rgb(0xCCCCCC))
                            .child(format!("Preparing video: {title}"))
                            .into_any_element()
                    }
                }
                #[cfg(not(target_os = "macos"))]
                {
                    div()
                        .text_sm()
                        .text_color(rgb(0xCCCCCC))
                        .child(format!("Playing video audio stream: {title}"))
                        .into_any_element()
                }
            })
            .child(
                div().absolute().top_3().right_3().child(
                    Button::new("video-toggle-fs")
                        .small()
                        .ghost()
                        .icon(svg_icon(if self.video_fullscreen {
                            "icons/exit-fullscreen.svg"
                        } else {
                            "icons/fullscreen.svg"
                        }))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.video_fullscreen = !this.video_fullscreen;
                            cx.notify();
                        })),
                ),
            )
    }
}
