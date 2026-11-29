use serde::{Deserialize, Serialize};
use url::Url;

pub const FEATURED_TEACHER_IDS: [i64; 8] = [16, 42, 40, 53, 61, 8, 55, 1307];

const ALLOWED_MEDIA_HOSTS: [&str; 3] = [
    "dhammadownload.com",
    "www.dhammadownload.com",
    "www.abhidhammafoundation.org",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MediaKind {
    #[default]
    All,
    Audio,
    Video,
    Ebook,
}

impl MediaKind {
    pub fn from_db(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "audio" => Self::Audio,
            "video" => Self::Video,
            "ebook" => Self::Ebook,
            _ => Self::All,
        }
    }

    pub fn db_value(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Audio => Some("audio"),
            Self::Video => Some("video"),
            Self::Ebook => Some("ebook"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talk {
    pub id: i64,
    pub title: String,
    pub title_myanmar: Option<String>,
    pub format: String,
    pub language: String,
    pub url: String,
    pub file_size: Option<i64>,
    pub duration: Option<String>,
    pub date_recorded: Option<String>,
    pub location: Option<String>,
    pub teacher_id: Option<i64>,
    pub teacher_name: String,
    pub media_type: String,
}

impl Talk {
    pub fn kind(&self) -> MediaKind {
        MediaKind::from_db(&self.media_type)
    }
    pub fn format_lower(&self) -> String {
        self.format.trim().to_ascii_lowercase()
    }
    pub fn is_video(&self) -> bool {
        self.kind() == MediaKind::Video
    }
    pub fn is_ebook(&self) -> bool {
        self.kind() == MediaKind::Ebook
    }
    pub fn is_playable_natively(&self) -> bool {
        matches!(self.format_lower().as_str(), "mp3" | "mp4")
    }
    pub fn is_downloadable(&self) -> bool {
        matches!(self.format_lower().as_str(), "mp3" | "pdf")
    }

    pub fn validated_https_url(&self) -> Option<Url> {
        let mut parsed = Url::parse(self.url.trim()).ok()?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return None;
        }
        let host = parsed.host_str()?.to_ascii_lowercase();
        if !ALLOWED_MEDIA_HOSTS.contains(&host.as_str()) {
            return None;
        }
        if parsed.port().is_some() || !parsed.username().is_empty() || parsed.password().is_some() {
            return None;
        }
        parsed.set_scheme("https").ok()?;
        parsed.set_fragment(None);
        Some(parsed)
    }

    pub fn media_url_candidates(&self) -> Vec<Url> {
        let Some(parsed) = self.validated_https_url() else {
            return Vec::new();
        };
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        if host == "dhammadownload.com" || host == "www.dhammadownload.com" {
            ["www.dhammadownload.com", "dhammadownload.com"]
                .into_iter()
                .filter_map(|h| {
                    let mut c = parsed.clone();
                    c.set_host(Some(h)).ok()?;
                    Some(c)
                })
                .collect()
        } else {
            vec![parsed]
        }
    }

    pub fn download_candidates(&self) -> Vec<Url> {
        if !self.is_downloadable() {
            return Vec::new();
        }
        self.media_url_candidates()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teacher {
    pub id: i64,
    pub name: String,
    pub name_myanmar: Option<String>,
    pub talk_count: i64,
    pub is_featured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeacherDetail {
    pub id: i64,
    pub name: String,
    pub name_myanmar: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub talk_count: i64,
    pub is_featured: bool,
    pub collections: Vec<Collection>,
    pub top_talks: Vec<Talk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub teacher_id: Option<i64>,
    pub teacher_name: String,
    pub talk_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionDetail {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub teacher_id: Option<i64>,
    pub teacher_name: String,
    pub talk_count: i64,
    pub tracks: Vec<Talk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub media_type: String,
    pub language: String,
    pub count: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CatalogueSummary {
    pub total_items: i64,
    pub audio_count: i64,
    pub video_count: i64,
    pub ebook_count: i64,
    pub teacher_count: i64,
    pub collection_count: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    pub kind: MediaKind,
    pub language: Option<String>,
    pub teacher_id: Option<i64>,
    pub category_id: Option<i64>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchPage {
    pub items: Vec<Talk>,
    pub total: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuickSearchResults {
    pub teachers: Vec<Teacher>,
    pub collections: Vec<Collection>,
    pub talks: Vec<Talk>,
}

pub fn is_featured_teacher(id: i64) -> bool {
    FEATURED_TEACHER_IDS.contains(&id)
}

pub fn featured_rank(id: i64) -> usize {
    FEATURED_TEACHER_IDS
        .iter()
        .position(|&candidate| candidate == id)
        .unwrap_or(usize::MAX)
}
