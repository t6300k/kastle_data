use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LANG_CODES: [&str; 5] = ["ko", "en", "zh-cn", "zh-tw", "ja"];

pub fn lang_label(code: &str) -> &'static str {
    match code {
        "ko" => "한국어",
        "en" => "English",
        "zh-cn" => "简体中文",
        "zh-tw" => "繁體中文",
        "ja" => "日本語",
        _ => "Unknown",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SiteConfig {
    #[serde(default)]
    pub github_owner: String,
    #[serde(default)]
    pub github_repository: String,
    #[serde(default)]
    pub pages_base_url: String,
    #[serde(default)]
    pub default_language: String,
    #[serde(default)]
    pub supported_languages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CategoryTranslation {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Category {
    pub id: String,
    #[serde(default)]
    pub translations: BTreeMap<String, CategoryTranslation>,
}

impl Category {
    pub fn ensure_languages(&mut self) {
        for code in LANG_CODES {
            self.translations.entry(code.to_string()).or_default();
        }
    }

    pub fn display_name(&self) -> String {
        if let Some(ko) = self.translations.get("ko") {
            if !ko.name.trim().is_empty() {
                return ko.name.clone();
            }
        }
        if let Some(en) = self.translations.get("en") {
            if !en.name.trim().is_empty() {
                return en.name.clone();
            }
        }
        self.id.clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DatasetTranslation {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub learning_objective: String,
    #[serde(default)]
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FileEntry {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SplitArchive {
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub original_file_name: String,
    #[serde(default)]
    pub original_size: String,
    #[serde(default)]
    pub required_disk_space: String,
    #[serde(default)]
    pub original_sha256: String,
    #[serde(default)]
    pub restore_script_name: String,
    #[serde(default)]
    pub restore_script_url: String,
    #[serde(default)]
    pub checksum_file_name: String,
    #[serde(default)]
    pub checksum_file_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Dataset {
    pub id: String,
    pub slug: String,
    pub category: String,
    #[serde(default)]
    pub programs: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_draft")]
    pub status: String,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub translations: BTreeMap<String, DatasetTranslation>,
    #[serde(default)]
    pub problem_type: String,
    #[serde(default)]
    pub format: Vec<String>,
    #[serde(default)]
    pub file_size: String,
    #[serde(default)]
    pub file_size_bytes: u64,
    #[serde(default)]
    pub row_count: Option<u64>,
    #[serde(default)]
    pub image_count: Option<u64>,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default = "default_verify")]
    pub license: String,
    #[serde(default = "default_verify")]
    pub source: String,
    #[serde(default)]
    pub release_tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_archive: Option<SplitArchive>,
    #[serde(default)]
    pub files: Vec<FileEntry>,
    #[serde(default)]
    pub updated_at: String,
}

fn default_draft() -> String {
    "draft".to_string()
}

fn default_version() -> String {
    "1.0.0".to_string()
}

fn default_verify() -> String {
    "VERIFY_BEFORE_PUBLISH".to_string()
}

impl Dataset {
    pub fn ensure_defaults(&mut self) {
        for code in LANG_CODES {
            self.translations.entry(code.to_string()).or_default();
        }
        if self.programs.is_empty() && !self.category.is_empty() {
            self.programs.push(self.category.clone());
        }
    }

    pub fn display_title(&self) -> String {
        if let Some(ko) = self.translations.get("ko") {
            if !ko.title.trim().is_empty() {
                return ko.title.clone();
            }
        }
        if let Some(en) = self.translations.get("en") {
            if !en.title.trim().is_empty() {
                return en.title.clone();
            }
        }
        self.id.clone()
    }

    pub fn new_empty(index: usize, default_program: &str, today: &str) -> Self {
        let id = format!("new-dataset-{}", index);
        let mut ds = Self {
            id: id.clone(),
            slug: id.clone(),
            category: default_program.to_string(),
            programs: vec![default_program.to_string()],
            tags: Vec::new(),
            status: "draft".to_string(),
            featured: false,
            pinned: false,
            version: "1.0.0".to_string(),
            translations: BTreeMap::new(),
            problem_type: "classification".to_string(),
            format: vec!["ZIP".to_string()],
            file_size: String::new(),
            file_size_bytes: 0,
            row_count: None,
            image_count: None,
            models: Vec::new(),
            license: "VERIFY_BEFORE_PUBLISH".to_string(),
            source: "VERIFY_BEFORE_PUBLISH".to_string(),
            release_tag: format!("{}-v1.0.0", id),
            split_archive: None,
            files: Vec::new(),
            updated_at: today.to_string(),
        };
        ds.ensure_defaults();
        ds
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NoticeTranslation {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: String,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default = "default_notice_level")]
    pub level: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub translations: BTreeMap<String, NoticeTranslation>,
}

fn default_true() -> bool {
    true
}

fn default_notice_level() -> String {
    "info".to_string()
}

impl Notice {
    pub fn ensure_languages(&mut self) {
        for code in LANG_CODES {
            self.translations.entry(code.to_string()).or_default();
        }
        if self.level.trim().is_empty() {
            self.level = "info".to_string();
        }
    }

    pub fn display_title(&self) -> String {
        if let Some(ko) = self.translations.get("ko") {
            if !ko.title.trim().is_empty() {
                return ko.title.clone();
            }
        }
        if let Some(en) = self.translations.get("en") {
            if !en.title.trim().is_empty() {
                return en.title.clone();
            }
        }
        self.id.clone()
    }

    pub fn new_empty(id: String, today: &str) -> Self {
        let mut n = Self {
            id,
            active: true,
            level: "info".to_string(),
            created_at: today.to_string(),
            translations: BTreeMap::new(),
        };
        n.ensure_languages();
        n
    }
}
