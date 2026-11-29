use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "my-MM")]
    MyMm,
}

impl Locale {
    pub fn code(self) -> &'static str {
        match self {
            Self::EnUs => "en-US",
            Self::MyMm => "my-MM",
        }
    }

    pub fn from_code(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("my-MM") || raw.trim().eq_ignore_ascii_case("my") {
            Self::MyMm
        } else {
            Self::EnUs
        }
    }

    pub fn is_myanmar(self) -> bool {
        matches!(self, Self::MyMm)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::EnUs => "English",
            Self::MyMm => "မြန်မာ",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::EnUs => Self::MyMm,
            Self::MyMm => Self::EnUs,
        }
    }
}

pub fn localize_digits(input: &str, locale: Locale) -> String {
    if !locale.is_myanmar() {
        return input.to_string();
    }
    input
        .chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(0x1040 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

pub fn format_number(value: i64, locale: Locale) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let formatted: String = grouped.chars().rev().collect();
    let signed = if negative {
        format!("-{formatted}")
    } else {
        formatted
    };
    localize_digits(&signed, locale)
}

pub fn format_duration(seconds: f64, locale: Locale) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return localize_digits("0:00", locale);
    }
    let total = seconds.floor() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    let raw = if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    };
    localize_digits(&raw, locale)
}

pub fn format_bytes(bytes: u64, locale: Locale) -> String {
    let raw = if bytes >= 1_073_741_824 {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    };
    localize_digits(&raw, locale)
}

pub fn format_rate(rate: f32, locale: Locale) -> String {
    let raw = if (rate - rate.round()).abs() < 0.01 {
        format!("{}×", rate.round() as i32)
    } else if ((rate * 10.0) - (rate * 10.0).round()).abs() < 0.01 {
        format!("{rate:.1}×")
    } else {
        format!("{rate:.2}×")
    };
    localize_digits(&raw, locale)
}

#[derive(Debug, Clone, Copy)]
pub struct Copy {
    pub locale: Locale,
}

impl Copy {
    pub fn new(locale: Locale) -> Self {
        Self { locale }
    }
    pub fn pick<'a>(&self, en: &'a str, my: &'a str) -> &'a str {
        match self.locale {
            Locale::EnUs => en,
            Locale::MyMm => my,
        }
    }
    pub fn app_name(&self) -> &'static str {
        "Dhamma Echo"
    }
    pub fn nav_home(&self) -> &'static str {
        self.pick("Home", "ပင်မ")
    }
    pub fn nav_explore(&self) -> &'static str {
        self.pick("Explore", "ရှာဖွေရန်")
    }
    pub fn nav_teachers(&self) -> &'static str {
        self.pick("Teachers", "ဆရာတော်များ")
    }
    pub fn nav_collections(&self) -> &'static str {
        self.pick("Collections", "တရားစုစည်းမှုများ")
    }
    pub fn nav_library(&self) -> &'static str {
        self.pick("Library", "ကိုယ်ပိုင်စာကြည့်တိုက်")
    }
    pub fn nav_settings(&self) -> &'static str {
        self.pick("Settings", "ဆက်တင်များ")
    }
    pub fn search_placeholder(&self) -> &'static str {
        self.pick(
            "Search 47,000+ talks, teachers, collections…",
            "တရားတော်၊ ဆရာတော်၊ စုစည်းမှု ၄၇,၀၀၀+ ရှာဖွေပါ…",
        )
    }
    pub fn quick_search_hint(&self) -> &'static str {
        self.pick("Quick jump", "အမြန်ရှာရန်")
    }
    pub fn continue_listening(&self) -> &'static str {
        self.pick("Continue listening", "ဆက်လက်နာယူရန်")
    }
    pub fn featured_teachers(&self) -> &'static str {
        self.pick("Featured teachers", "အထူးဆရာတော်များ")
    }
    pub fn all_teachers(&self) -> &'static str {
        self.pick("All teachers", "ဆရာတော်အားလုံး")
    }
    pub fn recent_history(&self) -> &'static str {
        self.pick("Recently played", "မကြာသေးမီက နာယူခဲ့သော")
    }
    pub fn favorites(&self) -> &'static str {
        self.pick("Favorites", "အကြိုက်ဆုံးများ")
    }
    pub fn downloads(&self) -> &'static str {
        self.pick("Downloads", "ဒေါင်းလုဒ်များ")
    }
    pub fn history(&self) -> &'static str {
        self.pick("History", "နာယူမှုမှတ်တမ်း")
    }
    pub fn queue(&self) -> &'static str {
        self.pick("Up Next", "နောက်တစ်ပုဒ်စာရင်း")
    }
    pub fn clear_queue(&self) -> &'static str {
        self.pick("Clear queue", "စာရင်းရှင်းရန်")
    }
    pub fn play(&self) -> &'static str {
        self.pick("Play", "ဖွင့်ရန်")
    }
    pub fn pause(&self) -> &'static str {
        self.pick("Pause", "ခဏရပ်ရန်")
    }
    pub fn play_all(&self) -> &'static str {
        self.pick("Play all", "အားလုံးဖွင့်ရန်")
    }
    pub fn download_series(&self) -> &'static str {
        self.pick("Download series", "တစ်တွဲလုံးဒေါင်းရန်")
    }
    pub fn download(&self) -> &'static str {
        self.pick("Download", "ဒေါင်းလုဒ်")
    }
    pub fn downloaded(&self) -> &'static str {
        self.pick("Downloaded", "ဒေါင်းပြီး")
    }
    pub fn open_external(&self) -> &'static str {
        self.pick("Open", "ဖွင့်ရန်")
    }
    pub fn filter_all(&self) -> &'static str {
        self.pick("All", "အားလုံး")
    }
    pub fn filter_audio(&self) -> &'static str {
        self.pick("Audio", "အသံတရား")
    }
    pub fn filter_video(&self) -> &'static str {
        self.pick("Video", "ဗီဒီယို")
    }
    pub fn filter_ebook(&self) -> &'static str {
        self.pick("eBooks", "စာအုပ်များ")
    }
    pub fn back(&self) -> &'static str {
        self.pick("Back", "နောက်သို့")
    }
    pub fn appearance(&self) -> &'static str {
        self.pick("Appearance", "အသွင်အပြင်")
    }
    pub fn language(&self) -> &'static str {
        self.pick("Language", "ဘာသာစကား")
    }
    pub fn playback(&self) -> &'static str {
        self.pick("Playback", "ဖွင့်ဆိုမှု")
    }
    pub fn privacy(&self) -> &'static str {
        self.pick("Local-first & private", "စက်တွင်းသီးသန့် ကိုယ်ပိုင်လုံခြုံမှု")
    }
    pub fn privacy_body(&self) -> &'static str {
        self.pick(
            "Zero accounts, zero analytics, zero tracking. Your favorites, listening history, resume positions, and downloaded talks stay strictly on this device.",
            "အကောင့်မလို၊ ခြေရာခံမှုမရှိ၊ ကြော်ငြာမရှိပါ။ သင်၏ အကြိုက်ဆုံးတရားများ၊ နာယူမှုမှတ်တမ်းနှင့် ဒေါင်းလုဒ်ဖိုင်များသည် ဤစက်တွင်း၌သာ သိမ်းဆည်းထားပါသည်။",
        )
    }
    pub fn theme_system(&self) -> &'static str {
        self.pick("System", "စနစ်အတိုင်း")
    }
    pub fn theme_light(&self) -> &'static str {
        self.pick("Raw Cotton (Light)", "အလင်း")
    }
    pub fn theme_dark(&self) -> &'static str {
        self.pick("Monastic Lacquer (Dark)", "အမှောင်")
    }
    pub fn shortcuts(&self) -> &'static str {
        self.pick("Keyboard shortcuts", "ကီးဘုတ်အတိုကောက်များ")
    }
    pub fn load_more(&self) -> &'static str {
        self.pick("Load more", "ပိုမိုကြည့်ရှုရန်")
    }
    pub fn nothing_playing(&self) -> &'static str {
        self.pick(
            "Select a talk to begin listening",
            "နာယူရန် တရားတစ်ပုဒ် ရွေးချယ်ပါ",
        )
    }
    pub fn empty_results(&self) -> &'static str {
        self.pick("No matching talks found.", "ကိုက်ညီသော တရားတော် မတွေ့ပါ။")
    }
    pub fn retry(&self) -> &'static str {
        self.pick("Retry", "ပြန်ကြိုးစားရန်")
    }
    pub fn talks_unit(&self) -> &'static str {
        self.pick("talks", "ပုဒ်")
    }
    pub fn teachers_unit(&self) -> &'static str {
        self.pick("teachers", "ဆရာတော်")
    }
    pub fn collections_unit(&self) -> &'static str {
        self.pick("collections", "စုစည်းမှု")
    }
    pub fn ebooks_unit(&self) -> &'static str {
        self.pick("eBooks", "စာအုပ်")
    }
    pub fn theme_toggle(&self, is_dark: bool) -> &'static str {
        if is_dark {
            self.pick("Light", "အလင်း")
        } else {
            self.pick("Dark", "အမှောင်")
        }
    }
    pub fn collapse(&self) -> &'static str {
        self.pick("Collapse", "ချုံ့ရန်")
    }
    pub fn talks_heading(&self) -> &'static str {
        self.pick("Talks", "တရားတော်များ")
    }
    pub fn teacher_not_found(&self) -> &'static str {
        self.pick("Teacher not found.", "ဆရာတော် ရှာမတွေ့ပါ။")
    }
    pub fn collection_not_found(&self) -> &'static str {
        self.pick("Collection not found.", "တရားစုစည်းမှု ရှာမတွေ့ပါ။")
    }
    pub fn no_favorites(&self) -> &'static str {
        self.pick("No favorite talks yet.", "အကြိုက်ဆုံးတရားတော် မရှိသေးပါ။")
    }
    pub fn no_history(&self) -> &'static str {
        self.pick("No listening history yet.", "နာယူမှုမှတ်တမ်း မရှိသေးပါ။")
    }
    pub fn no_downloads(&self) -> &'static str {
        self.pick(
            "No offline downloads yet.",
            "ဒေါင်းလုဒ်လုပ်ထားသော တရားတော် မရှိသေးပါ။",
        )
    }
    pub fn remove(&self) -> &'static str {
        self.pick("Remove", "ဖယ်ရှားရန်")
    }
    pub fn page_size_label(&self) -> &'static str {
        self.pick("Catalogue page size:", "စာမျက်နှာတစ်ခုလျှင်:")
    }
    pub fn queued_unit(&self) -> &'static str {
        self.pick("queued", "ပုဒ် စီထားသည်")
    }
    pub fn queue_empty(&self) -> &'static str {
        self.pick(
            "Queue is empty. Add talks from Explore or any Collection.",
            "နောက်တစ်ပုဒ်စာရင်း အလွတ်ဖြစ်နေပါသည်။ ရှာဖွေရန် သို့မဟုတ် စုစည်းမှုမှ ထည့်သွင်းပါ။",
        )
    }
    pub fn added_to_queue(&self) -> &'static str {
        self.pick("Added to Up Next", "နောက်တစ်ပုဒ်စာရင်းသို့ ထည့်ပြီးပါပြီ")
    }
    pub fn filter_teachers_placeholder(&self) -> &'static str {
        self.pick("Filter teachers…", "ဆရာတော် ရှာဖွေရန်…")
    }
    pub fn filter_collections_placeholder(&self) -> &'static str {
        self.pick("Filter collections…", "စုစည်းမှု ရှာဖွေရန်…")
    }
    pub fn command_palette_placeholder(&self) -> &'static str {
        self.pick(
            "Jump to teacher, collection, or talk…",
            "ဆရာတော်၊ စုစည်းမှု၊ တရားတော် အမြန်ရှာရန်…",
        )
    }
    pub fn clear_filters(&self) -> &'static str {
        self.pick("Clear all", "အားလုံးရှင်းရန်")
    }
    pub fn clear_search(&self) -> &'static str {
        self.pick("Clear search", "ရှာဖွေမှုရှင်းရန်")
    }
    pub fn no_results_for(&self, query: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("No matching results for \"{query}\"."),
            Locale::MyMm => format!("\"{query}\" နှင့် ကိုက်ညီသော ရလဒ် မတွေ့ပါ။"),
        }
    }
    pub fn browse_explore(&self) -> &'static str {
        self.pick("Browse Explore", "တရားတော်များ ရှာဖွေရန်")
    }
    pub fn loading(&self) -> &'static str {
        self.pick("Loading…", "ဖွင့်နေပါသည်…")
    }
    pub fn welcome_title(&self) -> &'static str {
        self.pick(
            "A quiet desktop library for Dhamma talks",
            "တရားတော်များအတွက် ငြိမ်းချမ်းသော စာကြည့်တိုက်",
        )
    }
    pub fn welcome_body(&self) -> &'static str {
        self.pick(
            "Explore 47,000+ audio talks, videos, and eBooks from revered Myanmar teachers. Everything stays offline-friendly and private on your device.",
            "ဆရာတော်ကြီးများ၏ အသံတရား၊ ဗီဒီယိုနှင့် စာအုပ် ၄၇,၀၀၀+ ကို ရှာဖွေနာယူနိုင်ပါသည်။ အားလုံးကို စက်တွင်း၌သာ ကိုယ်ပိုင်သိမ်းဆည်းပါသည်။",
        )
    }
    pub fn explore_catalogue(&self) -> &'static str {
        self.pick("Explore catalogue", "တရားစာရင်း ရှာဖွေရန်")
    }
    pub fn view_all_in_explore(&self) -> &'static str {
        self.pick("View all in Explore", "ရှာဖွေရန်တွင် အားလုံးကြည့်ရန်")
    }
    pub fn active_downloads(&self) -> &'static str {
        self.pick("Active downloads", "ဒေါင်းလုဒ်လုပ်နေဆဲ")
    }
    pub fn cancel(&self) -> &'static str {
        self.pick("Cancel", "ပယ်ဖျက်ရန်")
    }
    pub fn download_failed(&self) -> &'static str {
        self.pick("Download failed", "ဒေါင်းလုဒ် မအောင်မြင်ပါ")
    }
    pub fn confirm_remove(&self) -> &'static str {
        self.pick("Confirm remove?", "ဖယ်ရှားမည်လား?")
    }
    pub fn confirm_clear(&self) -> &'static str {
        self.pick("Confirm clear?", "ရှင်းလင်းမည်လား?")
    }
    pub fn undo(&self) -> &'static str {
        self.pick("Undo", "နောက်ပြန်ပြင်ရန်")
    }
    pub fn repeat_off(&self) -> &'static str {
        self.pick("Repeat: Off", "ပြန်ဖွင့်မှု: ပိတ်")
    }
    pub fn repeat_one(&self) -> &'static str {
        self.pick("Repeat: Track", "ပြန်ဖွင့်မှု: တစ်ပုဒ်")
    }
    pub fn repeat_all(&self) -> &'static str {
        self.pick("Repeat: Queue", "ပြန်ဖွင့်မှု: စာရင်း")
    }
    pub fn sleep_timer(&self) -> &'static str {
        self.pick("Sleep timer", "အိပ်ချိန်သတ်မှတ်ရန်")
    }
    pub fn sleep_off(&self) -> &'static str {
        self.pick("Off", "ပိတ်")
    }
    pub fn sleep_end_of_talk(&self) -> &'static str {
        self.pick("End of talk", "တရားအဆုံး")
    }
    pub fn sleep_minutes(&self, mins: u32) -> String {
        let num = format_number(mins as i64, self.locale);
        match self.locale {
            Locale::EnUs => format!("{num}m"),
            Locale::MyMm => format!("{num} မိနစ်"),
        }
    }
    pub fn volume(&self) -> &'static str {
        self.pick("Volume", "အသံအတိုးအကျယ်")
    }
    pub fn mute(&self) -> &'static str {
        self.pick("Mute", "အသံပိတ်ရန်")
    }
    pub fn unmute(&self) -> &'static str {
        self.pick("Unmute", "အသံဖွင့်ရန်")
    }
    pub fn hide_video(&self) -> &'static str {
        self.pick("Hide video", "ဗီဒီယိုဝှက်ရန်")
    }
    pub fn show_video(&self) -> &'static str {
        self.pick("Show video", "ဗီဒီယိုပြရန်")
    }
    pub fn preparing_video(&self, title: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Preparing video: {title}"),
            Locale::MyMm => format!("ဗီဒီယို ပြင်ဆင်နေပါသည်: {title}"),
        }
    }
    pub fn playing_video_audio(&self, title: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Playing video audio stream: {title}"),
            Locale::MyMm => format!("ဗီဒီယို အသံဖွင့်နေပါသည်: {title}"),
        }
    }
    pub fn offline_storage(&self) -> &'static str {
        self.pick("Offline storage", "စက်တွင်းသိမ်းဆည်းမှု")
    }
    pub fn reveal_in_finder(&self) -> &'static str {
        self.pick("Open downloads folder", "ဒေါင်းလုဒ်ဖိုဒါ ဖွင့်ရန်")
    }
    pub fn clear_history(&self) -> &'static str {
        self.pick("Clear listening history", "နာယူမှုမှတ်တမ်း ရှင်းရန်")
    }
    pub fn history_cleared(&self) -> &'static str {
        self.pick("Listening history cleared", "နာယူမှုမှတ်တမ်း ရှင်းလင်းပြီးပါပြီ")
    }
    pub fn about(&self) -> &'static str {
        self.pick("About", "အကြောင်းအရာ")
    }
    pub fn version_label(&self, version: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Dhamma Echo v{version} · AGPL-3.0"),
            Locale::MyMm => format!("Dhamma Echo v{version} · AGPL-3.0"),
        }
    }
    pub fn dismiss(&self) -> &'static str {
        self.pick("Dismiss", "ပိတ်ရန်")
    }
    pub fn expand(&self) -> &'static str {
        self.pick("Expand", "ချဲ့ရန်")
    }
    pub fn shortcut_quick_jump(&self) -> &'static str {
        self.pick("Quick jump / Command Palette", "အမြန်ရှာရန် / Command Palette")
    }
    pub fn shortcut_focus_search(&self) -> &'static str {
        self.pick("Focus Explore search", "ရှာဖွေရန်အကွက်သို့ သွားရန်")
    }
    pub fn shortcut_play_pause(&self) -> &'static str {
        self.pick("Play / Pause", "ဖွင့်ရန် / ခဏရပ်ရန်")
    }
    pub fn shortcut_seek(&self) -> &'static str {
        self.pick("Seek backward / forward 15s", "၁၅ စက္ကန့် နောက်ဆုတ် / ရှေ့တိုး")
    }
    pub fn shortcut_next(&self) -> &'static str {
        self.pick("Next track in Up Next", "နောက်တစ်ပုဒ်သို့ သွားရန်")
    }
    pub fn shortcut_queue(&self) -> &'static str {
        self.pick("Open Up Next queue", "နောက်တစ်ပုဒ်စာရင်း ဖွင့်ရန်")
    }
    pub fn shortcut_sidebar(&self) -> &'static str {
        self.pick("Toggle sidebar", "ဘေးတန်း ချုံ့ရန် / ချဲ့ရန်")
    }
    pub fn shortcut_settings(&self) -> &'static str {
        self.pick("Open Settings", "ဆက်တင်များ ဖွင့်ရန်")
    }
    pub fn shortcut_mute(&self) -> &'static str {
        self.pick("Mute / Unmute audio", "အသံပိတ် / ဖွင့်")
    }
    pub fn shortcut_shortcuts(&self) -> &'static str {
        self.pick("Show keyboard shortcuts", "ကီးဘုတ်အတိုကောက်များ ပြရန်")
    }
    pub fn notif_downloaded(&self, title: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Downloaded: {title}"),
            Locale::MyMm => format!("ဒေါင်းလုဒ်ပြီးပါပြီ: {title}"),
        }
    }
    pub fn notif_downloading(&self, title: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Downloading: {title}"),
            Locale::MyMm => format!("ဒေါင်းလုဒ်လုပ်နေသည်: {title}"),
        }
    }
    pub fn notif_queued_downloads(&self, count: usize) -> String {
        let num = format_number(count as i64, self.locale);
        match self.locale {
            Locale::EnUs => format!("Queued {num} items for offline download"),
            Locale::MyMm => format!("အော့ဖ်လိုင်းဒေါင်းလုဒ်အတွက် {num} ပုဒ် စီထားပြီးပါပြီ"),
        }
    }
    pub fn notif_open_external_hint(&self) -> &'static str {
        self.pick(
            "This format can be opened externally in your browser.",
            "ဤဖိုင်အမျိုးအစားကို ဘရောက်ဆာတွင် ဖွင့်နိုင်ပါသည်။",
        )
    }
    pub fn notif_no_url(&self) -> &'static str {
        self.pick(
            "No approved HTTPS URL available.",
            "ခွင့်ပြုထားသော HTTPS လင့်ခ် မရှိပါ။",
        )
    }
    pub fn notif_player_init_failed(&self) -> &'static str {
        self.pick(
            "Unable to initialize native media player.",
            "မီဒီယာဖွင့်စက် စတင်၍မရပါ။",
        )
    }
    pub fn notif_queue_cleared(&self) -> &'static str {
        self.pick("Up Next queue cleared", "နောက်တစ်ပုဒ်စာရင်း ရှင်းလင်းပြီးပါပြီ")
    }
    pub fn notif_download_removed(&self) -> &'static str {
        self.pick("Offline download removed", "ဒေါင်းလုဒ်ဖိုင် ဖယ်ရှားပြီးပါပြီ")
    }
    pub fn sleep_paused_notif(&self) -> &'static str {
        self.pick(
            "Sleep timer finished — playback paused",
            "အိပ်ချိန်ပြည့်၍ ဖွင့်ဆိုမှု ရပ်တန့်ပြီးပါပြီ",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numbers_and_durations_in_both_locales() {
        assert_eq!(format_number(47960, Locale::EnUs), "47,960");
        assert_eq!(format_number(47960, Locale::MyMm), "၄၇,၉၆၀");
        assert_eq!(format_duration(3725.0, Locale::EnUs), "1:02:05");
        assert_eq!(format_duration(3725.0, Locale::MyMm), "၁:၀၂:၀၅");
        assert_eq!(format_bytes(15_728_640, Locale::EnUs), "15.0 MB");
        assert_eq!(format_rate(1.0, Locale::EnUs), "1×");
        assert_eq!(format_rate(1.5, Locale::EnUs), "1.5×");
        assert_eq!(format_rate(1.25, Locale::MyMm), "၁.၂၅×");
    }

    #[test]
    fn locale_roundtrip() {
        assert_eq!(Locale::from_code("my-MM"), Locale::MyMm);
        assert_eq!(Locale::from_code("en-US"), Locale::EnUs);
        assert_eq!(Locale::EnUs.toggle(), Locale::MyMm);
    }
}
