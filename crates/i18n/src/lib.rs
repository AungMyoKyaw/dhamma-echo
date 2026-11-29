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
    }

    #[test]
    fn locale_roundtrip() {
        assert_eq!(Locale::from_code("my-MM"), Locale::MyMm);
        assert_eq!(Locale::from_code("en-US"), Locale::EnUs);
        assert_eq!(Locale::EnUs.toggle(), Locale::MyMm);
    }
}
