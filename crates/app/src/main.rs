mod actions;
mod platform;
mod routes;
mod state;
mod views;

use dhamma_catalogue::CatalogueStore;
use dhamma_theme::{DhammaAssets, apply_bagan_theme, register_bundled_fonts};
use gpui_kit::component::TitleBar;
use gpui_kit::{App, AppContext as _, Bounds, KeyBinding, WindowBounds, WindowOptions, px, size};

use crate::{actions::*, platform::locate_catalogue_db, state::DhammaApp};

fn run_self_test() -> anyhow::Result<()> {
    let db_path = locate_catalogue_db()
        .ok_or_else(|| anyhow::anyhow!("dhamma.db not found during --self-test"))?;
    let store = CatalogueStore::open(&db_path)?;
    let summary = store.summary()?;
    anyhow::ensure!(summary.total_items > 0, "catalogue is empty");
    let featured = store.featured_teachers()?;
    anyhow::ensure!(!featured.is_empty(), "featured teachers missing");
    println!(
        "self-test ok: {} items, {} teachers ({} featured), {} collections",
        summary.total_items,
        summary.teacher_count,
        featured.len(),
        summary.collection_count
    );
    Ok(())
}

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        if let Err(err) = run_self_test() {
            eprintln!("self-test failed: {err}");
            std::process::exit(1);
        }
        return;
    }

    gpui_kit::application()
        .with_assets(DhammaAssets)
        .run(|cx: &mut App| {
            cx.set_app_identity("com.aungmyokyaw.dhammaecho", "Dhamma Echo");
            gpui_kit::init(cx);
            register_bundled_fonts(cx);
            apply_bagan_theme(false, None, cx);

            cx.bind_keys([
                KeyBinding::new("cmd-q", Quit, None),
                KeyBinding::new("ctrl-q", Quit, None),
                KeyBinding::new("cmd-w", CloseWindow, None),
                KeyBinding::new("cmd-k", OpenCommandPalette, Some("DhammaEcho")),
                KeyBinding::new("ctrl-k", OpenCommandPalette, Some("DhammaEcho")),
                KeyBinding::new("cmd-f", FocusSearch, Some("DhammaEcho")),
                KeyBinding::new("ctrl-f", FocusSearch, Some("DhammaEcho")),
                KeyBinding::new("cmd-b", ToggleSidebar, Some("DhammaEcho")),
                KeyBinding::new("ctrl-b", ToggleSidebar, Some("DhammaEcho")),
                KeyBinding::new("cmd-,", OpenSettings, Some("DhammaEcho")),
                KeyBinding::new("ctrl-,", OpenSettings, Some("DhammaEcho")),
                KeyBinding::new("cmd-shift-q", ToggleQueue, Some("DhammaEcho")),
                KeyBinding::new("space", TogglePlayPause, Some("DhammaEcho")),
                KeyBinding::new("j", SeekBack15, Some("DhammaEcho")),
                KeyBinding::new("l", SeekForward15, Some("DhammaEcho")),
                KeyBinding::new("left", SeekBack15, Some("DhammaEcho")),
                KeyBinding::new("right", SeekForward15, Some("DhammaEcho")),
                KeyBinding::new("n", NextTrack, Some("DhammaEcho")),
                KeyBinding::new("m", ToggleMute, Some("DhammaEcho")),
                KeyBinding::new("escape", ExitFullscreenVideo, Some("DhammaEcho")),
                KeyBinding::new("?", OpenShortcuts, Some("DhammaEcho")),
            ]);

            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.on_action(|_: &CloseWindow, cx| {
                if let Some(win) = cx.active_window() {
                    let _ = win.update(cx, |_, window, _| window.remove_window());
                }
            });

            let bounds = Bounds::centered(None, size(px(1240.), px(820.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(860.), px(620.))),
                    titlebar: Some(TitleBar::title_bar_options()),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| DhammaApp::new(window, cx)),
            )
            .expect("failed to open Dhamma Echo window");
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    use super::state::DhammaApp;
    use crate::routes::Route;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        AppContext as _, Bounds, Point, Role, TestAppContext, WindowBounds, WindowOptions, px, size,
    };

    #[gpui_kit::test]
    fn renders_home_and_navigates_routes(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (window, app) = cx.update(|cx| {
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1080.), px(720.)),
            };
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let temp = std::env::temp_dir()
                        .join(format!("dhamma-echo-ui-test-{}", std::process::id()));
                    let _ = std::fs::remove_dir_all(&temp);
                    cx.new(|cx| DhammaApp::new_with_data_dir(temp, window, cx))
                },
            )
            .expect("open test window")
        });

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("app-brand-title").role(), Some(Role::Heading));
            assert_eq!(window.find("app-brand-title").label(), Some("Dhamma Echo"));

            window.click("nav-explore", cx);
            window.render_frame(cx);
        })
        .expect("update test window");

        app.read_with(cx, |a, _| {
            assert_eq!(a.route, Route::Explore);
            assert!(a.summary.total_items > 40_000);
            assert!(!a.featured_teachers.is_empty());
        });

        cx.update_window(window, |_, window, cx| {
            window.click("nav-teachers", cx);
            window.render_frame(cx);
            window.click("nav-collections", cx);
            window.render_frame(cx);
            window.click("nav-library", cx);
            window.render_frame(cx);
            window.click("nav-settings", cx);
            window.render_frame(cx);
            window.click("set-lang-my", cx);
            window.render_frame(cx);
            window.click("set-theme-dark", cx);
            window.render_frame(cx);
            window.click("sidebar-collapse-btn", cx);
            window.render_frame(cx);
        })
        .expect("walkthrough routes and settings");

        app.read_with(cx, |a, _| {
            assert_eq!(a.route, Route::Settings);
            assert_eq!(a.settings.locale, dhamma_i18n::Locale::MyMm);
            assert_eq!(
                a.settings.theme,
                dhamma_library_state::ThemePreference::Dark
            );
        });

        // Verify Explore filters, TitleBar back, and Theme toggle
        cx.update_window(window, |_, window, cx| {
            window.click("titlebar-theme-toggle", cx);
            window.render_frame(cx);
            window.click("nav-explore", cx);
            window.render_frame(cx);
            window.click("explore-filter-ebook", cx);
            window.render_frame(cx);
            window.click("explore-lang-en", cx);
            window.render_frame(cx);
            window.click("titlebar-back", cx);
            window.render_frame(cx);
        })
        .expect("explore filters and titlebar controls");

        app.read_with(cx, |a, _| {
            assert_eq!(a.explore_kind, dhamma_catalogue::MediaKind::Ebook);
            assert_eq!(a.explore_language.as_deref(), Some("english"));
            assert_eq!(
                a.settings.theme,
                dhamma_library_state::ThemePreference::Light
            );
        });
    }

    #[gpui_kit::test]
    fn opens_command_palette_queue_and_shortcuts_without_panicking(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (window, _app) = cx.update(|cx| {
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1080.), px(720.)),
            };
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let temp = std::env::temp_dir()
                        .join(format!("dhamma-echo-overlay-test-{}", std::process::id()));
                    let _ = std::fs::remove_dir_all(&temp);
                    cx.new(|cx| DhammaApp::new_with_data_dir(temp, window, cx))
                },
            )
            .expect("open test window")
        });

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("sidebar-quick-jump", cx);
            window.render_frame(cx);
            window.click("player-queue-btn", cx);
            window.render_frame(cx);
            window.click("titlebar-shortcuts", cx);
            window.render_frame(cx);
        })
        .expect("open overlays without re-entrant read panic");
    }

    #[gpui_kit::test]
    fn verifies_repeat_mute_and_explore_clear_filters(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (window, app) = cx.update(|cx| {
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1080.), px(720.)),
            };
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let temp = std::env::temp_dir()
                        .join(format!("dhamma-echo-ux-test-{}", std::process::id()));
                    let _ = std::fs::remove_dir_all(&temp);
                    cx.new(|cx| DhammaApp::new_with_data_dir(temp, window, cx))
                },
            )
            .expect("open test window")
        });

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("player-repeat", cx);
            window.render_frame(cx);
            window.click("nav-explore", cx);
            window.render_frame(cx);
            window.click("explore-filter-video", cx);
            window.render_frame(cx);
            window.click("explore-lang-en", cx);
            window.render_frame(cx);
            window.click("explore-clear-all", cx);
            window.render_frame(cx);
        })
        .expect("exercise repeat and clear filters");

        app.read_with(cx, |a, _| {
            assert_eq!(
                a.settings.repeat_mode,
                dhamma_library_state::RepeatMode::One
            );
            assert_eq!(a.explore_kind, dhamma_catalogue::MediaKind::All);
            assert_eq!(a.explore_language, None);
            assert!(dhamma_theme::has_teacher_portrait(16));
        });
    }
}
