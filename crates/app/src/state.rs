use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use dhamma_catalogue::{
    CatalogueStore, CatalogueSummary, Collection, CollectionDetail, MediaKind, QuickSearchResults,
    SearchQuery, Talk, Teacher, TeacherDetail,
};
use dhamma_downloads::{DownloadManager, DownloadStatus, remove_downloaded_file};
use dhamma_i18n::{Copy as UiCopy, Locale};
use dhamma_library_state::{HistoryEntry, SettingsState, ThemePreference, UiState, UserStateStore};
use dhamma_playback::{Playback, PlaybackEvent, VideoFrame};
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
    pub active_teacher: Option<TeacherDetail>,
    pub active_collection: Option<CollectionDetail>,

    // Explore state
    pub explore_kind: MediaKind,
    pub explore_language: Option<String>,
    pub explore_items: Vec<Talk>,
    pub explore_item_sizes: Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    pub explore_total: i64,
    pub explore_loading: bool,
    explore_gen: u64,
    command_gen: u64,
    pub explore_scroll: VirtualListScrollHandle,
    pub explore_input: Entity<InputState>,
    pub teachers_input: Entity<InputState>,
    pub collections_input: Entity<InputState>,
    pub command_input: Entity<InputState>,
    pub command_results: QuickSearchResults,

    // User library state
    pub favorites: HashSet<i64>,
    pub favorite_talks: Vec<Talk>,
    pub history: Vec<HistoryEntry>,
    pub history_talks: Vec<Talk>,
    pub resume_map: HashMap<i64, (f64, f64)>,
    pub queue_ids: Vec<i64>,
    pub queue_talks: Vec<Talk>,

    // Playback state
    pub current_talk: Option<Talk>,
    pub playback: Option<Playback>,
    pub is_playing: bool,
    pub is_buffering: bool,
    pub position: f64,
    pub duration: f64,
    pub playback_error: Option<String>,
    pub video_fullscreen: bool,
    pub latest_video_frame: Option<VideoFrame>,
    pub scrubber: Entity<SliderState>,
    pub is_scrubbing: bool,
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
        let teachers_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(copy.pick("Filter teachers…", "ဆရာတော် ရှာဖွေရန်…"))
        });
        let collections_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(copy.pick("Filter collections…", "စုစည်းမှု ရှာဖွေရန်…"))
        });
        let command_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(copy.pick(
                "Jump to teacher, collection, or talk…",
                "ဆရာတော်၊ စုစည်းမှု၊ တရားတော် အမြန်ရှာရန်…",
            ))
        });

        let scrubber = cx.new(|_| SliderState::new().min(0.0).max(1000.0).step(1.0));

        let mut subscriptions = Vec::new();
        subscriptions.push(
            cx.subscribe_in(&explore_input, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change | InputEvent::PressEnter { .. }) {
                    this.refresh_explore(false, cx);
                }
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&teachers_input, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh_teachers(cx);
                }
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&collections_input, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh_collections(cx);
                }
            }),
        );
        subscriptions.push(
            cx.subscribe_in(&command_input, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh_command_search(cx);
                }
            }),
        );
        subscriptions.push(cx.subscribe_in(&scrubber, window, |this, _, event, _, cx| {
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
                        this.seek_to(target, cx);
                    }
                }
            }
        }));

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
            active_teacher: None,
            active_collection: None,
            explore_kind: MediaKind::All,
            explore_language: None,
            explore_items: Vec::new(),
            explore_item_sizes: Rc::new(Vec::new()),
            explore_total: 0,
            explore_loading: false,
            explore_gen: 0,
            command_gen: 0,
            explore_scroll: VirtualListScrollHandle::new(),
            explore_input,
            teachers_input,
            collections_input,
            command_input,
            command_results: QuickSearchResults::default(),
            favorites,
            favorite_talks: Vec::new(),
            history,
            history_talks: Vec::new(),
            resume_map,
            queue_ids,
            queue_talks: Vec::new(),
            current_talk: None,
            playback: None,
            is_playing: false,
            is_buffering: false,
            position: 0.0,
            duration: 0.0,
            playback_error: None,
            video_fullscreen: false,
            latest_video_frame: None,
            scrubber,
            is_scrubbing: false,
            last_resume_save: Instant::now(),
            focus_handle: cx.focus_handle(),
            startup_error,
            _subscriptions: subscriptions,
        };

        app.apply_theme_preference(Some(window), cx);
        app.load_initial_catalogue_data(cx);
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
            if let Ok(c) = cat.collections(None, 120, 0) {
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
                        {
                            self.is_playing = snap.is_playing;
                            self.is_buffering = snap.is_buffering;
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
                        if let Some(talk) = &self.current_talk {
                            self.save_resume(talk.id, 0.0, self.duration);
                        }
                        self.play_next_in_queue(window, cx);
                        dirty = true;
                    }
                    PlaybackEvent::Failed(msg) => {
                        self.is_playing = false;
                        self.is_buffering = false;
                        self.playback_error = Some(msg);
                        dirty = true;
                    }
                }
            }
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
                    let title = self
                        .catalogue
                        .as_ref()
                        .and_then(|c| c.get_talk(*talk_id).ok().flatten())
                        .map(|t| t.title)
                        .unwrap_or_else(|| format!("Talk #{talk_id}"));
                    window.push_notification(
                        Notification::success(format!("Downloaded: {title}")),
                        cx,
                    );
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
            match target {
                Route::TeacherDetail(id) => {
                    self.active_teacher = self
                        .catalogue
                        .as_ref()
                        .and_then(|c| c.teacher_detail(id).ok().flatten());
                }
                Route::CollectionDetail(id) => {
                    self.active_collection = self
                        .catalogue
                        .as_ref()
                        .and_then(|c| c.collection_detail(id).ok().flatten());
                }
                Route::Library(_) => {
                    self.refresh_user_talk_lists();
                }
                _ => {}
            }
            cx.notify();
        }
    }

    pub fn navigate_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.route_history.pop() {
            self.route = prev;
            cx.notify();
        }
    }

    fn rebuild_explore_sizes(&mut self) {
        self.explore_item_sizes =
            Rc::new(vec![
                gpui_kit::size(gpui_kit::px(1200.), gpui_kit::px(64.));
                self.explore_items.len()
            ]);
    }

    pub fn refresh_explore(&mut self, append: bool, cx: &mut Context<Self>) {
        let query = SearchQuery {
            text: self.explore_input.read(cx).value().to_string(),
            kind: self.explore_kind,
            language: self.explore_language.clone(),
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

    pub fn retry_playback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(talk) = self.current_talk.clone() {
            self.play_talk(talk, window, cx);
        }
    }

    pub fn refresh_teachers(&mut self, cx: &mut Context<Self>) {
        let query = self.teachers_input.read(cx).value().to_string();
        if let Some(cat) = &self.catalogue
            && let Ok(list) = cat.teachers((!query.trim().is_empty()).then_some(query.as_str()))
        {
            self.teachers = list;
        }
        cx.notify();
    }

    pub fn refresh_collections(&mut self, cx: &mut Context<Self>) {
        let query = self.collections_input.read(cx).value().to_string();
        if let Some(cat) = &self.catalogue
            && let Ok(list) =
                cat.collections((!query.trim().is_empty()).then_some(query.as_str()), 120, 0)
        {
            self.collections = list;
        }
        cx.notify();
    }

    pub fn refresh_command_search(&mut self, cx: &mut Context<Self>) {
        let query = self.command_input.read(cx).value().to_string();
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
                    cx.notify();
                }
            });
        })
        .detach();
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
        } else {
            self.playback_error = Some("Unable to initialize native media player.".to_string());
        }
        cx.notify();
    }

    pub fn toggle_play_pause(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pb) = self.playback.as_mut() {
            if pb.wants_playback() {
                pb.pause();
                self.is_playing = false;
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

    pub fn seek_by(&mut self, delta: f64, cx: &mut Context<Self>) {
        let target = (self.position + delta).clamp(0.0, self.duration.max(0.0));
        self.seek_to(target, cx);
    }

    pub fn seek_to(&mut self, target: f64, cx: &mut Context<Self>) {
        self.position = target.max(0.0);
        if let Some(pb) = self.playback.as_mut() {
            pb.seek(self.position);
        }
        if let Some(t) = &self.current_talk {
            self.save_resume(t.id, self.position, self.duration);
        }
        cx.notify();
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

    pub fn enqueue_talk(&mut self, talk_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if !self.queue_ids.contains(&talk_id) {
            self.queue_ids.push(talk_id);
            if let Some(store) = self.user_state.as_mut() {
                let _ = store.save_queue_ids(&self.queue_ids);
            }
            self.refresh_user_talk_lists();
            window.push_notification(Notification::info("Added to Up Next"), cx);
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

    pub fn clear_queue(&mut self, cx: &mut Context<Self>) {
        self.queue_ids.clear();
        self.queue_talks.clear();
        if let Some(store) = self.user_state.as_mut() {
            let _ = store.save_queue_ids(&[]);
        }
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
                Notification::warning("This format can be opened externally in your browser."),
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
                window.push_notification(
                    Notification::info(format!("Downloading: {}", talk.title)),
                    cx,
                );
            }
            Err(e) => {
                window.push_notification(Notification::error(e.to_string()), cx);
            }
        }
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
                    started += 1;
                }
            }
        }
        if started > 0 {
            window.push_notification(
                Notification::info(format!("Queued {started} items for offline download")),
                cx,
            );
        }
        cx.notify();
    }

    pub fn delete_download(&mut self, talk_id: i64, cx: &mut Context<Self>) {
        if let Some(path) = self.downloaded_files.remove(&talk_id) {
            let _ = remove_downloaded_file(&path, &self.downloads_dir);
        }
        if let Some(store) = &self.user_state {
            let _ = store.remove_download(talk_id);
        }
        self.downloads.clear_terminal(talk_id);
        cx.notify();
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
            window.push_notification(
                Notification::warning("No approved HTTPS URL available."),
                cx,
            );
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

    pub fn set_locale(&mut self, locale: Locale, cx: &mut Context<Self>) {
        self.settings.locale = locale;
        if let Some(store) = &self.user_state {
            let _ = store.save_settings(&self.settings);
        }
        cx.notify();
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

    pub fn item_sizes_for_explore(&self) -> Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>> {
        Rc::clone(&self.explore_item_sizes)
    }
}
