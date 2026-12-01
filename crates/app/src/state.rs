use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use dhamma_catalogue::{
    CatalogueStore, CatalogueSummary, Collection, CollectionDetail, MediaKind, QuickSearchResults,
    SearchQuery, Talk, Teacher, TeacherDetail,
};
use dhamma_downloads::{DownloadManager, DownloadStatus, remove_downloaded_file};
use dhamma_i18n::Copy as UiCopy;
use dhamma_library_state::{
    HistoryEntry, RepeatMode, SettingsState, ThemePreference, UiState, UserStateStore,
};
use dhamma_playback::{Playback, PlaybackError, PlaybackEvent, VideoFrame};
use dhamma_theme::{BaganTokens, apply_bagan_theme};
use gpui_kit::base::VirtualListScrollHandle;
use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    input::{InputEvent, InputState},
    notification::Notification,
    slider::{SliderEvent, SliderState},
};
use gpui_kit::{App, AppContext as _, Context, Entity, FocusHandle, Subscription, Window};

use crate::{
    platform::{locate_catalogue_db, migration_sources, native_data_dir},
    routes::Route,
};

const SEARCH_DEBOUNCE_MS: u64 = 150;
const TALK_ROW_HEIGHT_PX: f32 = 62.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SleepTimer {
    #[default]
    Off,
    Until(Instant),
    EndOfTalk,
}

impl SleepTimer {
    pub fn remaining_minutes(&self) -> Option<u32> {
        match self {
            Self::Until(deadline) => {
                let rem = deadline.saturating_duration_since(Instant::now());
                Some(rem.as_secs().div_ceil(60).max(1) as u32)
            }
            _ => None,
        }
    }
}

pub const TEACHERS_PER_ROW: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppPlaybackError {
    InitFailed,
    TimedOut,
    Backend(String),
}

impl From<PlaybackError> for AppPlaybackError {
    fn from(err: PlaybackError) -> Self {
        match err {
            PlaybackError::TimedOut => Self::TimedOut,
            PlaybackError::Backend(msg) => Self::Backend(msg),
        }
    }
}

pub struct DhammaApp {
    pub catalogue_path: Option<PathBuf>,
    pub catalogue: Option<CatalogueStore>,
    pub user_state: Option<UserStateStore>,
    pub downloads_dir: PathBuf,
    pub downloads: DownloadManager,
    pub download_jobs: HashMap<i64, DownloadStatus>,
    pub downloaded_files: HashMap<i64, PathBuf>,

    pub settings: SettingsState,
    pub ui: UiState,
    pub route: Route,
    pub route_history: Vec<Route>,

    // Catalogue data
    pub summary: CatalogueSummary,
    pub featured_teachers: Vec<Teacher>,
    pub teachers: Vec<Teacher>,
    pub collections: Vec<Collection>,
    pub collections_limit: i64,
    pub active_teacher: Option<TeacherDetail>,
    pub active_collection: Option<CollectionDetail>,
    pub detail_loading: bool,

    // Explore state
    pub explore_kind: MediaKind,
    pub explore_language: Option<String>,
    pub explore_teacher_id: Option<i64>,
    pub explore_teacher_name: Option<String>,
    pub explore_items: Vec<Talk>,
    pub explore_item_sizes: Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    pub explore_total: i64,
    pub explore_loading: bool,
    explore_gen: u64,
    teachers_gen: u64,
    collections_gen: u64,
    detail_gen: u64,
    command_gen: u64,
    pub explore_scroll: VirtualListScrollHandle,
    pub teachers_scroll: VirtualListScrollHandle,
    pub teachers_row_sizes: Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    pub collection_detail_scroll: VirtualListScrollHandle,
    pub collection_detail_item_sizes: Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    pub explore_input: Entity<InputState>,
    pub teachers_input: Entity<InputState>,
    pub collections_input: Entity<InputState>,
    pub command_input: Entity<InputState>,
    pub command_results: QuickSearchResults,
    pub command_selected_idx: usize,

    // User library state
    pub favorites: HashSet<i64>,
    pub favorite_talks: Vec<Talk>,
    pub history: Vec<HistoryEntry>,
    pub history_talks: Vec<Talk>,
    pub resume_map: HashMap<i64, (f64, f64)>,
    pub queue_ids: Vec<i64>,
    pub queue_talks: Vec<Talk>,
    pub last_cleared_queue: Vec<i64>,
    pub downloaded_talks: Vec<Talk>,
    pub active_download_talks: HashMap<i64, Talk>,
    pub confirm_delete_download_id: Option<i64>,
    pub confirm_clear_history: bool,

    // Playback state
    pub current_talk: Option<Talk>,
    pub playback: Option<Playback>,
    pub is_playing: bool,
    pub is_buffering: bool,
    pub is_connecting_slowly: bool,
    pub position: f64,
    pub duration: f64,
    pub playback_error: Option<AppPlaybackError>,
    pub video_fullscreen: bool,
    pub video_minimized: bool,
    pub latest_video_frame: Option<VideoFrame>,
    pub scrubber: Entity<SliderState>,
    pub volume_slider: Entity<SliderState>,
    pub is_scrubbing: bool,
    pub sleep_timer: SleepTimer,
    last_resume_save: Instant,

    pub focus_handle: FocusHandle,
    pub startup_error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl DhammaApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let data_dir =
            native_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("dhamma-echo"));
        Self::new_with_data_dir(data_dir, window, cx)
    }

    pub fn new_with_data_dir(
        data_dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let downloads_dir = data_dir.join("downloads");
        let state_db_path = data_dir.join("state.sqlite");

        let mut startup_error = None;
        let catalogue_path = locate_catalogue_db();
        let catalogue = match catalogue_path.as_ref() {
            Some(path) => match CatalogueStore::open(path) {
                Ok(store) => Some(store),
                Err(e) => {
                    startup_error = Some(format!("Failed to open catalogue: {e}"));
                    None
                }
            },
            None => {
                startup_error = Some("Bundled dhamma.db catalogue was not found.".to_string());
                None
            }
        };

        let user_state = UserStateStore::open(&state_db_path, &migration_sources()).ok();
        let settings = user_state
            .as_ref()
            .and_then(|s| s.load_settings().ok())
            .unwrap_or_default();
        let ui = user_state
            .as_ref()
            .and_then(|s| s.load_ui_state().ok())
            .unwrap_or_default();

        let favorites = user_state
            .as_ref()
            .and_then(|s| s.load_favorites().ok())
            .unwrap_or_default();
        let history = user_state
            .as_ref()
            .and_then(|s| s.load_history().ok())
            .unwrap_or_default();
        let resume_map = user_state
            .as_ref()
            .and_then(|s| s.load_resume_map().ok())
            .unwrap_or_default();
        let downloaded_files = user_state
            .as_ref()
            .and_then(|s| s.load_downloads().ok())
            .unwrap_or_default();
        let queue_ids = user_state
            .as_ref()
            .and_then(|s| s.load_queue_ids().ok())
            .unwrap_or_default();

        let copy = UiCopy::new(settings.locale);

        let explore_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(copy.search_placeholder()));
        let teachers_input = cx
            .new(|cx| InputState::new(window, cx).placeholder(copy.filter_teachers_placeholder()));
        let collections_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(copy.filter_collections_placeholder())
        });
        let command_input = cx
            .new(|cx| InputState::new(window, cx).placeholder(copy.command_palette_placeholder()));

        let scrubber = cx.new(|_| SliderState::new().min(0.0).max(1000.0).step(1.0));
        let initial_vol = (settings.volume * 100.0).round();
        let volume_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(initial_vol)
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(
            cx.subscribe_in(
                &explore_input,
                window,
                |this, _, event, _, cx| match event {
                    InputEvent::Change => this.refresh_explore_debounced(cx),
                    InputEvent::PressEnter { .. } => this.refresh_explore(false, cx),
                    _ => {}
                },
            ),
        );
        subscriptions.push(
            cx.subscribe_in(
                &teachers_input,
                window,
                |this, _, event, _, cx| match event {
                    InputEvent::Change => this.refresh_teachers_debounced(cx),
                    InputEvent::PressEnter { .. } => this.refresh_teachers(cx),
                    _ => {}
                },
            ),
        );
        subscriptions.push(
            cx.subscribe_in(
                &collections_input,
                window,
                |this, _, event, _, cx| match event {
                    InputEvent::Change => this.refresh_collections_debounced(cx),
                    InputEvent::PressEnter { .. } => this.refresh_collections(cx),
                    _ => {}
                },
            ),
        );
        subscriptions.push(cx.subscribe_in(
            &command_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::Change => this.refresh_command_search_debounced(cx),
                InputEvent::PressEnter { .. } if this.activate_command_selection(window, cx) => {
                    window.close_dialog(cx);
                }
                _ => {}
            },
        ));
        subscriptions.push(
            cx.subscribe_in(&scrubber, window, |this, _, event, window, cx| {
                let dur = this.duration.max(0.0);
                match event {
                    SliderEvent::Change(val) => {
                        this.is_scrubbing = true;
                        if dur > 0.0 {
                            this.position = (val.end() as f64 / 1000.0) * dur;
                        }
                        cx.notify();
                    }
                    SliderEvent::Release(val) => {
                        this.is_scrubbing = false;
                        if dur > 0.0 {
                            let target = (val.end() as f64 / 1000.0) * dur;
                            this.seek_to(target, Some(window), cx);
                        }
                    }
                }
            }),
        );
        subscriptions.push(
            cx.subscribe_in(
                &volume_slider,
                window,
                |this, _, event, _, cx| match event {
                    SliderEvent::Change(val) | SliderEvent::Release(val) => {
                        this.set_volume(val.end() / 100.0, cx);
                    }
                },
            ),
        );

        subscriptions.push(cx.observe_window_appearance(window, |this, window, cx| {
            if this.settings.theme == ThemePreference::System {
                this.apply_theme_preference(Some(window), cx);
                cx.notify();
            }
        }));

        let mut app = Self {
            catalogue_path,
            catalogue,
            user_state,
            downloads_dir,
            downloads: DownloadManager::new(),
            download_jobs: HashMap::new(),
            downloaded_files,
            settings,
            ui,
            route: Route::Home,
            route_history: Vec::new(),
            summary: CatalogueSummary::default(),
            featured_teachers: Vec::new(),
            teachers: Vec::new(),
            collections: Vec::new(),
            collections_limit: 120,
            active_teacher: None,
            active_collection: None,
            detail_loading: false,
            explore_kind: MediaKind::All,
            explore_language: None,
            explore_teacher_id: None,
            explore_teacher_name: None,
            explore_items: Vec::new(),
            explore_item_sizes: Rc::new(Vec::new()),
            explore_total: 0,
            explore_loading: false,
            explore_gen: 0,
            teachers_gen: 0,
            collections_gen: 0,
            detail_gen: 0,
            command_gen: 0,
            explore_scroll: VirtualListScrollHandle::new(),
            teachers_scroll: VirtualListScrollHandle::new(),
            teachers_row_sizes: Rc::new(Vec::new()),
            collection_detail_scroll: VirtualListScrollHandle::new(),
            collection_detail_item_sizes: Rc::new(Vec::new()),
            explore_input,
            teachers_input,
            collections_input,
            command_input,
            command_results: QuickSearchResults::default(),
            command_selected_idx: 0,
            favorites,
            favorite_talks: Vec::new(),
            history,
            history_talks: Vec::new(),
            resume_map,
            queue_ids,
            queue_talks: Vec::new(),
            last_cleared_queue: Vec::new(),
            downloaded_talks: Vec::new(),
            active_download_talks: HashMap::new(),
            confirm_delete_download_id: None,
            confirm_clear_history: false,
            current_talk: None,
            playback: None,
            is_playing: false,
            is_buffering: false,
            is_connecting_slowly: false,
            position: 0.0,
            duration: 0.0,
            playback_error: None,
            video_fullscreen: false,
            video_minimized: false,
            latest_video_frame: None,
            scrubber,
            volume_slider,
            is_scrubbing: false,
            sleep_timer: SleepTimer::Off,
            last_resume_save: Instant::now(),
            focus_handle: cx.focus_handle(),
            startup_error,
            _subscriptions: subscriptions,
        };

        app.apply_theme_preference(Some(window), cx);
        app.load_initial_catalogue_data(cx);
        app.sync_scrubber(window, cx);
        app.start_poll_loop(window, cx);
        app
    }

    pub fn copy(&self) -> UiCopy {
        UiCopy::new(self.settings.locale)
    }

    pub fn bagan(&self, cx: &App) -> BaganTokens {
        BaganTokens::for_mode(cx.theme().is_dark())
    }

    fn load_initial_catalogue_data(&mut self, cx: &mut Context<Self>) {
        if let Some(cat) = &self.catalogue {
            if let Ok(s) = cat.summary() {
                self.summary = s;
            }
            if let Ok(ft) = cat.featured_teachers() {
                self.featured_teachers = ft;
            }
            if let Ok(t) = cat.teachers(None) {
                self.teachers = t;
            }
            if let Ok(c) = cat.collections(None, self.collections_limit, 0) {
                self.collections = c;
            }
            if let Ok(page) = cat.search_media(&SearchQuery {
                limit: self.settings.browse_limit,
                ..Default::default()
            }) {
                self.explore_items = page.items;
                self.explore_total = page.total;
            }
            if let Ok(q) = cat.quick_search("", 6) {
                self.command_results = q;
            }
            if let Some(last_id) = self.ui.current_talk_id
                && let Ok(Some(talk)) = cat.get_talk(last_id)
            {
                if let Some(&(pos, dur)) = self.resume_map.get(&last_id) {
                    self.position = pos;
                    self.duration = dur;
                }
                self.current_talk = Some(talk);
            }
        }
        self.rebuild_teachers_row_sizes();
        self.rebuild_explore_sizes();
        self.refresh_user_talk_lists();
        cx.notify();
    }

    fn start_poll_loop(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let keep_going = this.update_in(cx, |app, window, cx| {
                    app.poll_background(window, cx);
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn poll_background(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut dirty = false;

        // Check countdown sleep timer
        if let SleepTimer::Until(deadline) = self.sleep_timer
            && Instant::now() >= deadline
        {
            self.sleep_timer = SleepTimer::Off;
            if let Some(pb) = self.playback.as_mut() {
                pb.pause();
            }
            self.is_playing = false;
            if let Some(t) = &self.current_talk {
                self.save_resume(t.id, self.position, self.duration);
            }
            window.push_notification(Notification::info(self.copy().sleep_paused_notif()), cx);
            dirty = true;
        }

        let mut clear_playback = false;
        if let Some(pb) = self.playback.as_mut() {
            let events = pb.poll();
            let new_frame = pb.latest_video_frame();
            if new_frame.is_some() {
                self.latest_video_frame = new_frame;
                dirty = true;
            }
            for event in events {
                match event {
                    PlaybackEvent::Progress(snap) => {
                        if self.is_playing != snap.is_playing
                            || self.is_buffering != snap.is_buffering
                            || self.is_connecting_slowly != snap.is_connecting_slowly
                        {
                            self.is_playing = snap.is_playing;
                            self.is_buffering = snap.is_buffering;
                            self.is_connecting_slowly = snap.is_connecting_slowly;
                            dirty = true;
                        }
                        if snap.is_playing
                            && (self.playback_error.is_some() || self.is_connecting_slowly)
                        {
                            self.playback_error = None;
                            self.is_connecting_slowly = false;
                            dirty = true;
                        }
                        if !self.is_scrubbing && (self.position - snap.position).abs() > 0.2 {
                            self.position = snap.position;
                            dirty = true;
                        }
                        if snap.duration > 0.0 && (self.duration - snap.duration).abs() > 0.2 {
                            self.duration = snap.duration;
                            dirty = true;
                        }
                        if !self.is_scrubbing && self.duration > 0.0 {
                            let norm =
                                ((self.position / self.duration).clamp(0.0, 1.0) * 1000.0) as f32;
                            self.scrubber.update(cx, |s, cx| {
                                s.set_value(norm, window, cx);
                            });
                        }
                        if self.is_playing
                            && self.last_resume_save.elapsed() >= Duration::from_secs(5)
                            && let Some(talk) = &self.current_talk
                        {
                            self.save_resume(talk.id, self.position, self.duration);
                            self.last_resume_save = Instant::now();
                        }
                    }
                    PlaybackEvent::Ended => {
                        self.is_playing = false;
                        self.is_buffering = false;
                        self.is_connecting_slowly = false;
                        let finished_talk = self.current_talk.clone();
                        if let Some(talk) = &finished_talk {
                            self.save_resume(talk.id, 0.0, self.duration);
                        }
                        if self.sleep_timer == SleepTimer::EndOfTalk {
                            self.sleep_timer = SleepTimer::Off;
                            window.push_notification(
                                Notification::info(self.copy().sleep_paused_notif()),
                                cx,
                            );
                        } else {
                            match self.settings.repeat_mode {
                                RepeatMode::One => {
                                    if let Some(talk) = finished_talk {
                                        self.play_talk(talk, window, cx);
                                    }
                                }
                                RepeatMode::All => {
                                    if self.queue_ids.is_empty() {
                                        if let Some(talk) = finished_talk {
                                            self.play_talk(talk, window, cx);
                                        }
                                    } else {
                                        if let Some(talk) = finished_talk {
                                            self.queue_ids.push(talk.id);
                                        }
                                        self.play_next_in_queue(window, cx);
                                    }
                                }
                                RepeatMode::Off => {
                                    self.play_next_in_queue(window, cx);
                                }
                            }
                        }
                        dirty = true;
                    }
                    PlaybackEvent::Failed(err) => {
                        self.is_playing = false;
                        self.is_buffering = false;
                        self.is_connecting_slowly = false;
                        self.playback_error = Some(err.into());
                        clear_playback = true;
                        dirty = true;
                    }
                }
            }
        }
        if clear_playback {
            self.playback = None;
        }

        // Poll downloads
        let snap = self.downloads.snapshot();
        if snap != self.download_jobs {
            for (talk_id, status) in &snap {
                if let DownloadStatus::Completed { path } = status
                    && !self.downloaded_files.contains_key(talk_id)
                {
                    if let Some(store) = &self.user_state {
                        let _ = store.record_download(*talk_id, path);
                    }
                    self.downloaded_files.insert(*talk_id, path.clone());
                    self.active_download_talks.remove(talk_id);
                    self.refresh_user_talk_lists();
                    let title = self
                        .catalogue
                        .as_ref()
                        .and_then(|c| c.get_talk(*talk_id).ok().flatten())
                        .map(|t| t.title)
                        .unwrap_or_else(|| format!("Talk #{talk_id}"));
                    let msg = self.copy().notif_downloaded(&title);
                    window.push_notification(Notification::success(msg), cx);
                }
            }
            self.download_jobs = snap;
            dirty = true;
        }

        if dirty {
            cx.notify();
        }
    }

    pub fn navigate(&mut self, target: Route, cx: &mut Context<Self>) {
        if self.route != target {
            self.route_history.push(self.route);
            if self.route_history.len() > 30 {
                self.route_history.remove(0);
            }
            self.route = target;
            self.confirm_delete_download_id = None;
            self.confirm_clear_history = false;
            self.load_route_data(target, cx);
            cx.notify();
        }
    }

    pub fn navigate_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.route_history.pop() {
            self.route = prev;
            self.confirm_delete_download_id = None;
            self.confirm_clear_history = false;
            self.load_route_data(prev, cx);
            cx.notify();
        }
    }

    fn load_route_data(&mut self, target: Route, cx: &mut Context<Self>) {
        match target {
            Route::TeacherDetail(id) => {
                if self.active_teacher.as_ref().map(|t| t.id) == Some(id) {
                    self.detail_loading = false;
                    return;
                }
                self.active_teacher = None;
                self.detail_loading = true;
                self.detail_gen = self.detail_gen.wrapping_add(1);
                let gen_id = self.detail_gen;
                if let Some(db_path) = self.catalogue_path.clone() {
                    let task = cx.background_executor().spawn(async move {
                        CatalogueStore::open(&db_path)
                            .and_then(|store| store.teacher_detail(id))
                            .ok()
                            .flatten()
                    });
                    cx.spawn(async move |this, cx| {
                        let detail = task.await;
                        let _ = this.update(cx, |app, cx| {
                            if app.detail_gen == gen_id {
                                app.active_teacher = detail;
                                app.detail_loading = false;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                } else {
                    self.detail_loading = false;
                }
            }
            Route::CollectionDetail(id) => {
                if self.active_collection.as_ref().map(|c| c.id) == Some(id) {
                    self.detail_loading = false;
                    return;
                }
                self.active_collection = None;
                self.detail_loading = true;
                self.detail_gen = self.detail_gen.wrapping_add(1);
                let gen_id = self.detail_gen;
                if let Some(db_path) = self.catalogue_path.clone() {
                    let task = cx.background_executor().spawn(async move {
                        CatalogueStore::open(&db_path)
                            .and_then(|store| store.collection_detail(id))
                            .ok()
                            .flatten()
                    });
                    cx.spawn(async move |this, cx| {
                        let detail = task.await;
                        let _ = this.update(cx, |app, cx| {
                            if app.detail_gen == gen_id {
                                app.collection_detail_item_sizes = Rc::new(
                                    detail
                                        .as_ref()
                                        .map(|d| {
                                            vec![
                                                gpui_kit::size(
                                                    gpui_kit::px(0.),
                                                    gpui_kit::px(TALK_ROW_HEIGHT_PX),
                                                );
                                                d.tracks.len()
                                            ]
                                        })
                                        .unwrap_or_default(),
                                );
                                app.active_collection = detail;
                                app.detail_loading = false;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                } else {
                    self.detail_loading = false;
                }
            }
            Route::Library(_) => {
                self.detail_loading = false;
                self.refresh_user_talk_lists();
            }
            _ => {
                self.detail_loading = false;
            }
        }
    }

    fn rebuild_explore_sizes(&mut self) {
        self.explore_item_sizes = Rc::new(vec![
            gpui_kit::size(
                gpui_kit::px(0.),
                gpui_kit::px(TALK_ROW_HEIGHT_PX)
            );
            self.explore_items.len()
        ]);
    }

    pub fn refresh_explore_debounced(&mut self, cx: &mut Context<Self>) {
        self.explore_gen = self.explore_gen.wrapping_add(1);
        let gen_id = self.explore_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SEARCH_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.explore_gen == gen_id {
                    app.refresh_explore(false, cx);
                }
            });
        })
        .detach();
    }

    pub fn refresh_explore(&mut self, append: bool, cx: &mut Context<Self>) {
        let query = SearchQuery {
            text: self.explore_input.read(cx).value().to_string(),
            kind: self.explore_kind,
            language: self.explore_language.clone(),
            teacher_id: self.explore_teacher_id,
            limit: self.settings.browse_limit,
            offset: if append {
                self.explore_items.len() as i64
            } else {
                0
            },
            ..Default::default()
        };
        self.explore_gen = self.explore_gen.wrapping_add(1);
        let gen_id = self.explore_gen;

        let Some(db_path) = self.catalogue_path.clone() else {
            return;
        };
        self.explore_loading = true;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            CatalogueStore::open(&db_path)
                .and_then(|store| store.search_media(&query))
                .ok()
        });

        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if app.explore_gen != gen_id {
                    return;
                }
                app.explore_loading = false;
                if let Some(page) = result {
                    if append {
                        app.explore_items.extend(page.items);
                    } else {
                        app.explore_items = page.items;
                    }
                    app.explore_total = page.total;
                    app.rebuild_explore_sizes();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_explore_kind(&mut self, kind: MediaKind, cx: &mut Context<Self>) {
        if self.explore_kind != kind {
            self.explore_kind = kind;
            self.refresh_explore(false, cx);
        }
    }

    pub fn set_explore_language(&mut self, lang: Option<String>, cx: &mut Context<Self>) {
        if self.explore_language != lang {
            self.explore_language = lang;
            self.refresh_explore(false, cx);
        }
    }

    pub fn open_teacher_in_explore(
        &mut self,
        teacher_id: i64,
        teacher_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explore_teacher_id = Some(teacher_id);
        self.explore_teacher_name = Some(teacher_name);
        self.explore_kind = MediaKind::All;
        self.explore_language = None;
        self.explore_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.navigate(Route::Explore, cx);
        self.refresh_explore(false, cx);
    }

    pub fn clear_explore_teacher(&mut self, cx: &mut Context<Self>) {
        self.explore_teacher_id = None;
        self.explore_teacher_name = None;
        self.refresh_explore(false, cx);
    }

    pub fn clear_explore_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.explore_kind = MediaKind::All;
        self.explore_language = None;
        self.explore_teacher_id = None;
        self.explore_teacher_name = None;
        self.explore_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refresh_explore(false, cx);
    }

    pub fn has_active_explore_filters(&self, cx: &App) -> bool {
        !self.explore_input.read(cx).value().trim().is_empty()
            || self.explore_kind != MediaKind::All
            || self.explore_language.is_some()
            || self.explore_teacher_id.is_some()
    }

    pub fn retry_playback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(talk) = self.current_talk.clone() {
            self.play_talk(talk, window, cx);
        }
    }

    pub fn playback_error_text(&self) -> Option<String> {
        let copy = self.copy();
        self.playback_error.as_ref().map(|err| match err {
            AppPlaybackError::InitFailed => copy.notif_player_init_failed().to_string(),
            AppPlaybackError::TimedOut => copy.playback_timed_out().to_string(),
            AppPlaybackError::Backend(msg) if msg.trim().is_empty() => {
                copy.playback_failed().to_string()
            }
            AppPlaybackError::Backend(msg) => msg.clone(),
        })
    }

    pub fn dismiss_playback_error(&mut self, cx: &mut Context<Self>) {
        self.playback_error = None;
        cx.notify();
    }

    pub fn cancel_loading(&mut self, cx: &mut Context<Self>) {
        if let Some(mut pb) = self.playback.take() {
            pb.stop();
        }
        self.is_playing = false;
        self.is_buffering = false;
        self.is_connecting_slowly = false;
        self.playback_error = None;
        cx.notify();
    }

    pub fn toggle_video_minimized(&mut self, cx: &mut Context<Self>) {
        self.video_minimized = !self.video_minimized;
        if self.video_minimized {
            self.video_fullscreen = false;
        }
        cx.notify();
    }

    pub fn refresh_teachers_debounced(&mut self, cx: &mut Context<Self>) {
        self.teachers_gen = self.teachers_gen.wrapping_add(1);
        let gen_id = self.teachers_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SEARCH_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.teachers_gen == gen_id {
                    app.refresh_teachers(cx);
                }
            });
        })
        .detach();
    }

    pub fn refresh_teachers(&mut self, cx: &mut Context<Self>) {
        let query = self.teachers_input.read(cx).value().to_string();
        self.teachers_gen = self.teachers_gen.wrapping_add(1);
        let gen_id = self.teachers_gen;
        let Some(db_path) = self.catalogue_path.clone() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            CatalogueStore::open(&db_path)
                .and_then(|store| {
                    store.teachers((!query.trim().is_empty()).then_some(query.as_str()))
                })
                .ok()
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if app.teachers_gen == gen_id
                    && let Some(list) = result
                {
                    app.teachers = list;
                    app.rebuild_teachers_row_sizes();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn clear_teachers_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.teachers_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refresh_teachers(cx);
    }

    pub fn refresh_collections_debounced(&mut self, cx: &mut Context<Self>) {
        self.collections_gen = self.collections_gen.wrapping_add(1);
        let gen_id = self.collections_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SEARCH_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.collections_gen == gen_id {
                    app.refresh_collections(cx);
                }
            });
        })
        .detach();
    }

    pub fn refresh_collections(&mut self, cx: &mut Context<Self>) {
        self.collections_limit = 120;
        self.fetch_collections(cx);
    }

    pub fn load_more_collections(&mut self, cx: &mut Context<Self>) {
        self.collections_limit += 120;
        self.fetch_collections(cx);
    }

    fn fetch_collections(&mut self, cx: &mut Context<Self>) {
        let query = self.collections_input.read(cx).value().to_string();
        let limit = self.collections_limit;
        self.collections_gen = self.collections_gen.wrapping_add(1);
        let gen_id = self.collections_gen;
        let Some(db_path) = self.catalogue_path.clone() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            CatalogueStore::open(&db_path)
                .and_then(|store| {
                    store.collections(
                        (!query.trim().is_empty()).then_some(query.as_str()),
                        limit,
                        0,
                    )
                })
                .ok()
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if app.collections_gen == gen_id
                    && let Some(list) = result
                {
                    app.collections = list;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn clear_collections_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.collections_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refresh_collections(cx);
    }

    pub fn refresh_command_search_debounced(&mut self, cx: &mut Context<Self>) {
        self.command_gen = self.command_gen.wrapping_add(1);
        let gen_id = self.command_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SEARCH_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.command_gen == gen_id {
                    app.refresh_command_search(cx);
                }
            });
        })
        .detach();
    }

    pub fn refresh_command_search(&mut self, cx: &mut Context<Self>) {
        let query = self.command_input.read(cx).value().to_string();
        self.command_selected_idx = 0;
        self.command_gen = self.command_gen.wrapping_add(1);
        let gen_id = self.command_gen;
        let Some(db_path) = self.catalogue_path.clone() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            CatalogueStore::open(&db_path)
                .and_then(|store| store.quick_search(&query, 6))
                .ok()
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if app.command_gen == gen_id
                    && let Some(res) = result
                {
                    app.command_results = res;
                    app.command_selected_idx = 0;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn command_item_count(&self) -> usize {
        self.command_results.teachers.len().min(4)
            + self.command_results.collections.len().min(4)
            + self.command_results.talks.len().min(5)
    }

    pub fn move_command_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.command_item_count();
        if count == 0 {
            self.command_selected_idx = 0;
            return;
        }
        let next = (self.command_selected_idx as isize + delta).rem_euclid(count as isize);
        self.command_selected_idx = next as usize;
        cx.notify();
    }

    pub fn activate_command_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let idx = self.command_selected_idx;
        let t_len = self.command_results.teachers.len().min(4);
        if idx < t_len {
            let tid = self.command_results.teachers[idx].id;
            self.navigate(Route::TeacherDetail(tid), cx);
            return true;
        }
        let c_idx = idx - t_len;
        let c_len = self.command_results.collections.len().min(4);
        if c_idx < c_len {
            let cid = self.command_results.collections[c_idx].id;
            self.navigate(Route::CollectionDetail(cid), cx);
            return true;
        }
        let talk_idx = c_idx - c_len;
        let talk_len = self.command_results.talks.len().min(5);
        if talk_idx < talk_len {
            let talk = self.command_results.talks[talk_idx].clone();
            self.play_talk(talk, window, cx);
            return true;
        }
        false
    }

    pub fn refresh_user_talk_lists(&mut self) {
        let Some(cat) = &self.catalogue else {
            return;
        };
        let fav_ids: Vec<i64> = self.favorites.iter().copied().collect();
        self.favorite_talks = cat.get_talks_by_ids(&fav_ids).unwrap_or_default();
        let hist_ids: Vec<i64> = self.history.iter().map(|h| h.talk_id).collect();
        self.history_talks = cat.get_talks_by_ids(&hist_ids).unwrap_or_default();
        self.queue_talks = cat.get_talks_by_ids(&self.queue_ids).unwrap_or_default();
        let dl_ids: Vec<i64> = self.downloaded_files.keys().copied().collect();
        self.downloaded_talks = cat.get_talks_by_ids(&dl_ids).unwrap_or_default();
    }

    pub fn play_talk(&mut self, talk: Talk, window: &mut Window, cx: &mut Context<Self>) {
        if !talk.is_playable_natively() {
            self.open_talk_externally(&talk, window, cx);
            return;
        }
        if let Some(prev) = &self.current_talk {
            self.save_resume(prev.id, self.position, self.duration);
        }
        if let Some(mut pb) = self.playback.take() {
            pb.stop();
        }
        self.latest_video_frame = None;
        self.playback_error = None;
        self.is_connecting_slowly = false;
        if talk.is_video() {
            self.video_minimized = false;
        }

        let resume_pos = self
            .resume_map
            .get(&talk.id)
            .map(|(p, _)| *p)
            .unwrap_or(0.0);
        let rate = self.settings.playback_rate;
        let is_video = talk.is_video();

        let opened = if let Some(local_path) = self.downloaded_files.get(&talk.id)
            && local_path.is_file()
        {
            Playback::open_local(local_path, resume_pos, rate, is_video)
        } else {
            let candidates = talk.media_url_candidates();
            Playback::open_remote(candidates, resume_pos, rate, is_video)
        };

        if let Some(mut pb) = opened {
            pb.set_volume(self.settings.volume);
            pb.set_muted(self.settings.muted);
            pb.play();
            self.playback = Some(pb);
            self.is_playing = true;
            self.is_buffering = true;
            self.position = resume_pos;
            self.duration = self
                .resume_map
                .get(&talk.id)
                .map(|(_, d)| *d)
                .unwrap_or(0.0);
            self.ui.current_talk_id = Some(talk.id);
            if let Some(store) = &self.user_state {
                let _ = store.record_history(talk.id);
                let _ = store.save_ui_state(&self.ui);
                if let Ok(h) = store.load_history() {
                    self.history = h;
                }
            }
            self.current_talk = Some(talk);
            self.refresh_user_talk_lists();
            self.sync_scrubber(window, cx);
        } else {
            self.is_playing = false;
            self.is_buffering = false;
            self.is_connecting_slowly = false;
            self.playback_error = Some(AppPlaybackError::InitFailed);
        }
        cx.notify();
    }

    pub fn toggle_play_pause(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pb) = self.playback.as_mut() {
            if pb.wants_playback() || self.is_buffering {
                pb.pause();
                self.is_playing = false;
                self.is_buffering = false;
                self.is_connecting_slowly = false;
                if let Some(t) = &self.current_talk {
                    self.save_resume(t.id, self.position, self.duration);
                }
            } else {
                pb.play();
                self.is_playing = true;
            }
            cx.notify();
        } else if let Some(talk) = self.current_talk.clone() {
            self.play_talk(talk, window, cx);
        }
    }

    pub fn seek_by(&mut self, delta: f64, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let target = (self.position + delta).clamp(0.0, self.duration.max(0.0));
        self.seek_to(target, window, cx);
    }

    pub fn seek_to(&mut self, target: f64, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.position = target.max(0.0);
        if let Some(pb) = self.playback.as_mut() {
            pb.seek(self.position);
        }
        if let Some(t) = &self.current_talk {
            self.save_resume(t.id, self.position, self.duration);
        }
        if let Some(w) = window {
            self.sync_scrubber(w, cx);
        }
        cx.notify();
    }

    fn sync_scrubber(&self, window: &mut Window, cx: &mut Context<Self>) {
        let norm = if self.duration > 0.0 {
            ((self.position / self.duration).clamp(0.0, 1.0) * 1000.0) as f32
        } else {
            0.0
        };
        self.scrubber.update(cx, |s, cx| {
            s.set_value(norm, window, cx);
        });
    }

    pub fn cycle_playback_rate(&mut self, cx: &mut Context<Self>) {
        const RATES: [f32; 6] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
        let idx = RATES
            .iter()
            .position(|r| (*r - self.settings.playback_rate).abs() < 0.01)
            .unwrap_or(1);
        self.set_playback_rate(RATES[(idx + 1) % RATES.len()], cx);
    }

    pub fn set_playback_rate(&mut self, rate: f32, cx: &mut Context<Self>) {
        self.settings.playback_rate = rate;
        self.settings.sanitize();
        if let Some(pb) = self.playback.as_mut() {
            pb.set_rate(self.settings.playback_rate);
        }
        if let Some(store) = &self.user_state {
            let _ = store.save_settings(&self.settings);
        }
        cx.notify();
    }

    pub fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        self.settings.volume = volume.clamp(0.0, 1.0);
        if self.settings.volume > 0.0 && self.settings.muted {
            self.settings.muted = false;
        }
        if let Some(pb) = self.playback.as_mut() {
            pb.set_volume(self.settings.volume);
            pb.set_muted(self.settings.muted);
        }
        if let Some(store) = &self.user_state {
            let _ = store.save_settings(&self.settings);
        }
        cx.notify();
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.settings.muted = !self.settings.muted;
        if let Some(pb) = self.playback.as_mut() {
            pb.set_muted(self.settings.muted);
        }
        if let Some(store) = &self.user_state {
            let _ = store.save_settings(&self.settings);
        }
        cx.notify();
    }

    pub fn cycle_repeat_mode(&mut self, cx: &mut Context<Self>) {
        self.set_repeat_mode(self.settings.repeat_mode.next(), cx);
    }

    pub fn set_repeat_mode(&mut self, mode: RepeatMode, cx: &mut Context<Self>) {
        self.settings.repeat_mode = mode;
        if let Some(store) = &self.user_state {
            let _ = store.save_settings(&self.settings);
        }
        cx.notify();
    }

    pub fn set_sleep_timer(&mut self, timer: SleepTimer, cx: &mut Context<Self>) {
        self.sleep_timer = timer;
        cx.notify();
    }

    pub fn enqueue_talk(&mut self, talk_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if !self.queue_ids.contains(&talk_id) {
            self.queue_ids.push(talk_id);
            if let Some(store) = self.user_state.as_mut() {
                let _ = store.save_queue_ids(&self.queue_ids);
            }
            self.refresh_user_talk_lists();
            let msg = self.copy().added_to_queue();
            window.push_notification(Notification::info(msg), cx);
            cx.notify();
        }
    }

    pub fn play_series(&mut self, tracks: &[Talk], window: &mut Window, cx: &mut Context<Self>) {
        let playable: Vec<Talk> = tracks
            .iter()
            .filter(|t| t.is_playable_natively())
            .cloned()
            .collect();
        if let Some((first, rest)) = playable.split_first() {
            self.queue_ids = rest.iter().map(|t| t.id).collect();
            if let Some(store) = self.user_state.as_mut() {
                let _ = store.save_queue_ids(&self.queue_ids);
            }
            self.play_talk(first.clone(), window, cx);
        }
    }

    pub fn play_next_in_queue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.queue_ids.is_empty() {
            return;
        }
        let next_id = self.queue_ids.remove(0);
        if let Some(store) = self.user_state.as_mut() {
            let _ = store.save_queue_ids(&self.queue_ids);
        }
        if let Some(talk) = self
            .catalogue
            .as_ref()
            .and_then(|c| c.get_talk(next_id).ok().flatten())
        {
            self.play_talk(talk, window, cx);
        } else {
            self.refresh_user_talk_lists();
            cx.notify();
        }
    }

    pub fn remove_from_queue(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.queue_ids.len() {
            self.queue_ids.remove(idx);
            if let Some(store) = self.user_state.as_mut() {
                let _ = store.save_queue_ids(&self.queue_ids);
            }
            self.refresh_user_talk_lists();
            cx.notify();
        }
    }

    pub fn clear_queue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.queue_ids.is_empty() {
            return;
        }
        self.last_cleared_queue = self.queue_ids.clone();
        self.queue_ids.clear();
        self.queue_talks.clear();
        if let Some(store) = self.user_state.as_mut() {
            let _ = store.save_queue_ids(&[]);
        }
        window.push_notification(Notification::info(self.copy().notif_queue_cleared()), cx);
        cx.notify();
    }

    pub fn undo_clear_queue(&mut self, cx: &mut Context<Self>) {
        if self.last_cleared_queue.is_empty() {
            return;
        }
        self.queue_ids = std::mem::take(&mut self.last_cleared_queue);
        if let Some(store) = self.user_state.as_mut() {
            let _ = store.save_queue_ids(&self.queue_ids);
        }
        self.refresh_user_talk_lists();
        cx.notify();
    }

    pub fn toggle_favorite(&mut self, talk_id: i64, cx: &mut Context<Self>) {
        if self.favorites.remove(&talk_id) {
            if let Some(store) = &self.user_state {
                let _ = store.remove_favorite(talk_id);
            }
        } else {
            self.favorites.insert(talk_id);
            if let Some(store) = &self.user_state {
                let _ = store.add_favorite(talk_id);
            }
        }
        self.refresh_user_talk_lists();
        cx.notify();
    }

    pub fn start_download(&mut self, talk: &Talk, window: &mut Window, cx: &mut Context<Self>) {
        let candidates = talk.download_candidates();
        if candidates.is_empty() {
            window.push_notification(
                Notification::warning(self.copy().notif_open_external_hint()),
                cx,
            );
            return;
        }
        match self.downloads.start_download(
            talk.id,
            &talk.format_lower(),
            candidates,
            self.downloads_dir.clone(),
        ) {
            Ok(()) => {
                self.active_download_talks.insert(talk.id, talk.clone());
                let msg = self.copy().notif_downloading(&talk.title);
                window.push_notification(Notification::info(msg), cx);
            }
            Err(e) => {
                window.push_notification(Notification::error(e.to_string()), cx);
            }
        }
        cx.notify();
    }

    pub fn cancel_download(&mut self, talk_id: i64, cx: &mut Context<Self>) {
        self.downloads.cancel(talk_id);
        self.downloads.clear_terminal(talk_id);
        self.active_download_talks.remove(&talk_id);
        cx.notify();
    }

    pub fn download_series(
        &mut self,
        tracks: &[Talk],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut started = 0usize;
        for talk in tracks {
            if talk.is_downloadable() && !self.downloaded_files.contains_key(&talk.id) {
                let candidates = talk.download_candidates();
                if self
                    .downloads
                    .start_download(
                        talk.id,
                        &talk.format_lower(),
                        candidates,
                        self.downloads_dir.clone(),
                    )
                    .is_ok()
                {
                    self.active_download_talks.insert(talk.id, talk.clone());
                    started += 1;
                }
            }
        }
        if started > 0 {
            let msg = self.copy().notif_queued_downloads(started);
            window.push_notification(Notification::info(msg), cx);
        }
        cx.notify();
    }

    pub fn request_delete_download(
        &mut self,
        talk_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.confirm_delete_download_id == Some(talk_id) {
            self.confirm_delete_download_id = None;
            self.delete_download(talk_id, window, cx);
        } else {
            self.confirm_delete_download_id = Some(talk_id);
            cx.notify();
        }
    }

    pub fn delete_download(&mut self, talk_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.downloaded_files.remove(&talk_id) {
            let _ = remove_downloaded_file(&path, &self.downloads_dir);
        }
        if let Some(store) = &self.user_state {
            let _ = store.remove_download(talk_id);
        }
        self.downloads.clear_terminal(talk_id);
        self.refresh_user_talk_lists();
        window.push_notification(Notification::info(self.copy().notif_download_removed()), cx);
        cx.notify();
    }

    pub fn offline_storage_bytes(&self) -> u64 {
        self.downloaded_files
            .values()
            .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
            .sum()
    }

    pub fn reveal_downloads_folder(&self) {
        let _ = fs::create_dir_all(&self.downloads_dir);
        let _ = open::that(&self.downloads_dir);
    }

    pub fn request_clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm_clear_history {
            self.confirm_clear_history = false;
            if let Some(store) = &self.user_state {
                let _ = store.clear_history();
            }
            self.history.clear();
            self.history_talks.clear();
            window.push_notification(Notification::info(self.copy().history_cleared()), cx);
            cx.notify();
        } else {
            self.confirm_clear_history = true;
            cx.notify();
        }
    }

    pub fn open_talk_externally(
        &mut self,
        talk: &Talk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(local) = self.downloaded_files.get(&talk.id)
            && local.is_file()
        {
            let _ = open::that(local);
            return;
        }
        if let Some(url) = talk.validated_https_url() {
            let _ = open::that(url.as_str());
        } else {
            window.push_notification(Notification::warning(self.copy().notif_no_url()), cx);
        }
    }

    pub fn set_theme(
        &mut self,
        pref: ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings.theme = pref;
        if let Some(store) = &self.user_state {
            let _ = store.save_settings(&self.settings);
        }
        self.apply_theme_preference(Some(window), cx);
        cx.notify();
    }

    pub fn apply_theme_preference(&self, window: Option<&mut Window>, cx: &mut App) {
        let is_dark = match self.settings.theme {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => matches!(
                window
                    .as_ref()
                    .map(|w| w.appearance())
                    .unwrap_or_else(|| cx.window_appearance()),
                gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark
            ),
        };
        apply_bagan_theme(is_dark, window, cx);
    }

    pub fn set_browse_limit(&mut self, limit: i64, cx: &mut Context<Self>) {
        self.settings.browse_limit = limit;
        self.settings.sanitize();
        if let Some(store) = &self.user_state {
            let _ = store.save_settings(&self.settings);
        }
        self.refresh_explore(false, cx);
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.ui.sidebar_collapsed = !self.ui.sidebar_collapsed;
        if let Some(store) = &self.user_state {
            let _ = store.save_ui_state(&self.ui);
        }
        cx.notify();
    }

    fn save_resume(&mut self, talk_id: i64, pos: f64, dur: f64) {
        self.resume_map.insert(talk_id, (pos, dur));
        if let Some(store) = &self.user_state {
            let _ = store.save_resume(talk_id, pos, dur);
        }
    }

    fn rebuild_teachers_row_sizes(&mut self) {
        let row_count = self.teachers.len().div_ceil(TEACHERS_PER_ROW);
        self.teachers_row_sizes =
            Rc::new(vec![
                gpui_kit::size(gpui_kit::px(1200.), gpui_kit::px(84.));
                row_count
            ]);
    }

    pub fn item_sizes_for_teachers(&self) -> Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>> {
        Rc::clone(&self.teachers_row_sizes)
    }

    pub fn item_sizes_for_explore(&self) -> Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>> {
        Rc::clone(&self.explore_item_sizes)
    }

    pub fn item_sizes_for_collection_detail(&self) -> Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>> {
        Rc::clone(&self.collection_detail_item_sizes)
    }
}
