#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analyzer;
mod github;
mod huggingface;
mod models;
mod secure_store;
mod translate;

use analyzer::FileMetadataSummary;
use chrono::Local;
use eframe::egui::{self, Color32, FontId, Margin, RichText, Rounding, Stroke, TextStyle, Vec2};
use github::DeployRunStatus;
use huggingface::TransferProgress;
use models::{lang_label, Category, Dataset, FileEntry, Notice, LANG_CODES};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use translate::TranslatedPair;

const BRAND_BLUE: Color32 = Color32::from_rgb(43, 104, 223);
const BRAND_NAVY: Color32 = Color32::from_rgb(15, 41, 92);
const BRAND_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
const BRAND_BLUE_SOFT: Color32 = Color32::from_rgb(235, 245, 253);
const BRAND_BLUE_BORDER: Color32 = Color32::from_rgb(197, 224, 250);
const SUCCESS_GREEN: Color32 = Color32::from_rgb(5, 150, 105);
const SUCCESS_BG: Color32 = Color32::from_rgb(236, 253, 245);
const WARN_AMBER: Color32 = Color32::from_rgb(180, 83, 9);
const WARN_BG: Color32 = Color32::from_rgb(255, 251, 235);
const DANGER_RED: Color32 = Color32::from_rgb(185, 28, 28);
const DANGER_BG: Color32 = Color32::from_rgb(254, 242, 242);
const DANGER_BORDER: Color32 = Color32::from_rgb(252, 165, 165);
const DISABLED_BG: Color32 = Color32::from_rgb(226, 232, 240);
const DISABLED_TEXT: Color32 = Color32::from_rgb(100, 116, 139);
const TEXT_DARK: Color32 = Color32::from_rgb(15, 23, 42);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(71, 85, 105);
const CANVAS_BG: Color32 = Color32::from_rgb(241, 245, 249);
const CARD_BG: Color32 = Color32::from_rgb(255, 255, 255);
const SUBTLE_BG: Color32 = Color32::from_rgb(248, 250, 252);
const BORDER_LIGHT: Color32 = Color32::from_rgb(226, 232, 240);
const BORDER_STRONG: Color32 = Color32::from_rgb(203, 213, 225);

const KASTLE_LOGO_PNG: &[u8] = include_bytes!("../../assets/icons/kastle-logo.png");

#[derive(PartialEq, Eq, Clone, Copy)]
enum AdminTab {
    QuickUpload,
    ManageDatasets,
    ManagePrograms,
    ManageNotices,
    Settings,
}

#[derive(Clone, Copy)]
enum TranslateTarget {
    Draft,
    Dataset(usize),
    Program(usize),
    Notice(usize),
}

enum WorkerEvent {
    Progress(u8, String),
    UploadProgress(TransferProgress),
    TranslateDone {
        target: TranslateTarget,
        results: BTreeMap<String, TranslatedPair>,
    },
    PublishNewDone {
        dataset: Dataset,
        release_url: String,
    },
    PublishUpdateDone {
        dataset_index: usize,
        file_size: String,
        file_size_bytes: u64,
        format: Vec<String>,
        files: Vec<FileEntry>,
        release_url: String,
    },
    CommitDone(String),
    Error(String),
}

struct KastleAdminApp {
    workspace_dir: Option<PathBuf>,
    github_owner: String,
    github_repo: String,
    github_token: String,
    show_token: bool,
    token_saved_encrypted: bool,

    hf_repo: String,
    hf_token: String,
    show_hf_token: bool,
    hf_token_saved_encrypted: bool,

    gemini_key: String,
    show_gemini_key: bool,
    gemini_key_saved_encrypted: bool,

    tab: AdminTab,
    categories: Vec<Category>,
    datasets: Vec<Dataset>,
    notices: Vec<Notice>,

    // Tab 1: Quick 3-step Upload Draft
    draft: Dataset,
    draft_path: Option<PathBuf>,
    draft_summary: Option<FileMetadataSummary>,
    draft_lang_tab: usize,

    // Tab 2: Manage Existing Datasets
    selected_dataset: Option<usize>,
    manage_path: Option<PathBuf>,
    manage_summary: Option<FileMetadataSummary>,
    manage_lang_tab: usize,
    search_query: String,

    // Tab 3: Manage Programs
    selected_program: Option<usize>,
    program_lang_tab: usize,

    // Tab 4: Manage Notices
    selected_notice: Option<usize>,
    notice_lang_tab: usize,

    // Worker & Feedback
    dirty_datasets: bool,
    dirty_categories: bool,
    dirty_notices: bool,
    pending_changes: usize,
    is_busy: bool,
    progress_step: u8,
    progress_text: String,
    upload_progress: Option<TransferProgress>,
    last_success_banner: String,
    last_error_banner: String,
    worker_rx: Option<Receiver<WorkerEvent>>,
    logs: Vec<String>,
    show_logs: bool,

    // GitHub Pages Deploy Status Polling
    deploy_state: u8, // 0=unknown, 1=running, 2=success, 3=failed
    deploy_label: String,
    deploy_poll_until: Option<Instant>,
    last_deploy_poll: Option<Instant>,
    deploy_rx: Option<Receiver<Result<DeployRunStatus, String>>>,
    logo_texture: Option<egui::TextureHandle>,
}

impl KastleAdminApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts(&cc.egui_ctx);
        configure_style(&cc.egui_ctx);

        let workspace_dir = detect_workspace_dir();
        let today = Local::now().format("%Y-%m-%d").to_string();

        let mut app = Self {
            workspace_dir,
            github_owner: "t6300k".to_string(),
            github_repo: "kastle_data".to_string(),
            github_token: std::env::var("GITHUB_TOKEN").unwrap_or_default(),
            show_token: false,
            token_saved_encrypted: false,
            hf_repo: String::new(),
            hf_token: std::env::var("HF_TOKEN").unwrap_or_default(),
            show_hf_token: false,
            hf_token_saved_encrypted: false,
            gemini_key: std::env::var("GEMINI_API_KEY").unwrap_or_default(),
            show_gemini_key: false,
            gemini_key_saved_encrypted: false,
            tab: AdminTab::QuickUpload,
            categories: Vec::new(),
            datasets: Vec::new(),
            notices: Vec::new(),
            draft: Dataset::new_empty(1, "tabular-ml", &today),
            draft_path: None,
            draft_summary: None,
            draft_lang_tab: 0,
            selected_dataset: None,
            manage_path: None,
            manage_summary: None,
            manage_lang_tab: 0,
            search_query: String::new(),
            selected_program: None,
            program_lang_tab: 0,
            selected_notice: None,
            notice_lang_tab: 0,
            dirty_datasets: false,
            dirty_categories: false,
            dirty_notices: false,
            pending_changes: 0,
            is_busy: false,
            progress_step: 0,
            progress_text: String::new(),
            upload_progress: None,
            last_success_banner: String::new(),
            last_error_banner: String::new(),
            worker_rx: None,
            logs: Vec::new(),
            show_logs: false,
            deploy_state: 0,
            deploy_label: "배포 상태 확인".to_string(),
            deploy_poll_until: None,
            last_deploy_poll: None,
            deploy_rx: None,
            logo_texture: load_logo_texture(&cc.egui_ctx),
        };
        app.load_saved_credentials();
        app.load_initial_data();
        app.reset_draft();
        app.trigger_deploy_status_check();
        app
    }

    fn load_saved_credentials(&mut self) {
        if let Some(creds) = secure_store::load_credentials() {
            if !creds.owner.is_empty() {
                self.github_owner = creds.owner;
            }
            if !creds.repo.is_empty() {
                self.github_repo = creds.repo;
            }
            if !creds.github_token.is_empty() {
                self.github_token = creds.github_token;
                self.token_saved_encrypted = true;
            }
            if !creds.hf_repo.is_empty() {
                self.hf_repo = creds.hf_repo;
            }
            if !creds.hf_token.is_empty() {
                self.hf_token = creds.hf_token;
                self.hf_token_saved_encrypted = true;
            }
            if !creds.gemini_key.is_empty() {
                self.gemini_key = creds.gemini_key;
                self.gemini_key_saved_encrypted = true;
            }
        }
    }

    fn save_credentials(&mut self) {
        match secure_store::save_credentials(
            &self.github_owner,
            &self.github_repo,
            &self.github_token,
            &self.hf_repo,
            &self.hf_token,
            &self.gemini_key,
        ) {
            Ok(()) => {
                self.token_saved_encrypted = !self.github_token.trim().is_empty();
                self.hf_token_saved_encrypted = !self.hf_token.trim().is_empty();
                self.gemini_key_saved_encrypted = !self.gemini_key.trim().is_empty();
            }
            Err(e) => {
                self.last_error_banner = format!("암호화 저장 오류: {}", e);
                self.push_log(self.last_error_banner.clone());
            }
        }
    }

    fn validate_hf_connection(&self) -> Result<(), String> {
        let mut missing = Vec::new();
        if self.hf_repo.trim().is_empty() {
            missing.push("Hugging Face 데이터셋 저장소 (예: 아이디/kastle-datasets)");
        }
        if self.hf_token.trim().is_empty() {
            missing.push("Hugging Face Write 토큰");
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "연결 설정에서 다음 Hugging Face 항목을 입력해 주세요: {}",
                missing.join(", ")
            ))
        }
    }

    fn is_all_connected(&self) -> bool {
        self.validate_github_connection().is_ok() && self.validate_hf_connection().is_ok()
    }

    fn validate_github_connection(&self) -> Result<(), String> {
        let mut missing = Vec::new();
        if self.github_owner.trim().is_empty() {
            missing.push("GitHub Owner");
        }
        if self.github_repo.trim().is_empty() {
            missing.push("Repository 이름");
        }
        if self.github_token.trim().is_empty() {
            missing.push("GitHub PAT 토큰");
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "GitHub 연결 설정에서 다음 항목이 비어 있습니다: {}",
                missing.join(", ")
            ))
        }
    }

    fn is_github_connected(&self) -> bool {
        self.validate_github_connection().is_ok()
    }

    fn reset_draft(&mut self) {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let default_prog = self
            .categories
            .first()
            .map(|c| c.id.as_str())
            .unwrap_or("tabular-ml");
        let mut ds = Dataset::new_empty(self.datasets.len() + 1, default_prog, &today);
        ds.status = "published".to_string();
        self.draft = ds;
        self.draft_path = None;
        self.draft_summary = None;
    }

    fn cache_data_dir() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata)
                .join("kastle-dataset-admin")
                .join("cache")
        } else {
            std::env::temp_dir().join("kastle-dataset-admin-cache")
        }
    }

    fn load_initial_data(&mut self) {
        // 1. Try loading latest live data directly from GitHub (works standalone on any PC)
        if !self.github_owner.trim().is_empty() && !self.github_repo.trim().is_empty() {
            if let Ok(client) = github::build_client() {
                let owner = self.github_owner.trim();
                let repo = self.github_repo.trim();
                let token = self.github_token.trim();
                let cat_res = github::fetch_raw_file(&client, owner, repo, token, "data/categories.json");
                let ds_res = github::fetch_raw_file(&client, owner, repo, token, "data/datasets.json");
                if let (Ok(cat_raw), Ok(ds_raw)) = (cat_res, ds_res) {
                    if let (Ok(mut cats), Ok(mut dss)) = (
                        serde_json::from_str::<Vec<Category>>(&cat_raw),
                        serde_json::from_str::<Vec<Dataset>>(&ds_raw),
                    ) {
                        for c in &mut cats {
                            c.ensure_languages();
                        }
                        for d in &mut dss {
                            d.ensure_defaults();
                        }
                        self.categories = cats;
                        self.datasets = dss;
                        if let Ok(notice_raw) = github::fetch_raw_file(&client, owner, repo, token, "data/notices.json") {
                            if let Ok(mut nlist) = serde_json::from_str::<Vec<Notice>>(&notice_raw) {
                                for n in &mut nlist {
                                    n.ensure_languages();
                                }
                                self.notices = nlist;
                            }
                        }
                        self.selected_program = if self.categories.is_empty() { None } else { Some(0) };
                        self.selected_dataset = if self.datasets.is_empty() { None } else { Some(0) };
                        self.selected_notice = if self.notices.is_empty() { None } else { Some(0) };
                        self.push_log(format!(
                            "GitHub({}/{})에서 최신 목록을 불러왔습니다 (과정 {}개, 데이터셋 {}개, 공지 {}개).",
                            owner,
                            repo,
                            self.categories.len(),
                            self.datasets.len(),
                            self.notices.len()
                        ));
                        return;
                    }
                }
            }
        }

        // 2. Fallback to local workspace or app cache
        let data_dir = self
            .workspace_dir
            .as_ref()
            .map(|d| d.join("data"))
            .unwrap_or_else(Self::cache_data_dir);

        if let Ok(raw) = fs::read_to_string(data_dir.join("categories.json")) {
            if let Ok(mut list) = serde_json::from_str::<Vec<Category>>(&raw) {
                for c in &mut list {
                    c.ensure_languages();
                }
                self.categories = list;
                self.selected_program = if self.categories.is_empty() { None } else { Some(0) };
            }
        }

        if let Ok(raw) = fs::read_to_string(data_dir.join("datasets.json")) {
            if let Ok(mut list) = serde_json::from_str::<Vec<Dataset>>(&raw) {
                for d in &mut list {
                    d.ensure_defaults();
                }
                self.datasets = list;
                self.selected_dataset = if self.datasets.is_empty() { None } else { Some(0) };
            }
        }

        if let Ok(raw) = fs::read_to_string(data_dir.join("notices.json")) {
            if let Ok(mut list) = serde_json::from_str::<Vec<Notice>>(&raw) {
                for n in &mut list {
                    n.ensure_languages();
                }
                self.notices = list;
                self.selected_notice = if self.notices.is_empty() { None } else { Some(0) };
            }
        }
    }

    fn save_datasets_local(&mut self) -> Result<String, String> {
        let text = serde_json::to_string_pretty(&self.datasets)
            .map_err(|e| format!("JSON 직렬화 실패: {}", e))?
            + "\n";
        let target_dir = self
            .workspace_dir
            .as_ref()
            .map(|d| d.join("data"))
            .unwrap_or_else(Self::cache_data_dir);
        let _ = fs::create_dir_all(&target_dir);
        let path = target_dir.join("datasets.json");
        fs::write(&path, &text).map_err(|e| format!("파일 저장 실패: {}", e))?;
        self.push_log(format!("임시/로컬 저장 완료: {}", path.display()));
        Ok(text)
    }

    fn save_categories_local(&mut self) -> Result<String, String> {
        let text = serde_json::to_string_pretty(&self.categories)
            .map_err(|e| format!("JSON 직렬화 실패: {}", e))?
            + "\n";
        let target_dir = self
            .workspace_dir
            .as_ref()
            .map(|d| d.join("data"))
            .unwrap_or_else(Self::cache_data_dir);
        let _ = fs::create_dir_all(&target_dir);
        let path = target_dir.join("categories.json");
        fs::write(&path, &text).map_err(|e| format!("파일 저장 실패: {}", e))?;
        self.push_log(format!("임시/로컬 저장 완료: {}", path.display()));
        Ok(text)
    }

    fn save_notices_local(&mut self) -> Result<String, String> {
        let text = serde_json::to_string_pretty(&self.notices)
            .map_err(|e| format!("JSON 직렬화 실패: {}", e))?
            + "\n";
        let target_dir = self
            .workspace_dir
            .as_ref()
            .map(|d| d.join("data"))
            .unwrap_or_else(Self::cache_data_dir);
        let _ = fs::create_dir_all(&target_dir);
        let path = target_dir.join("notices.json");
        fs::write(&path, &text).map_err(|e| format!("파일 저장 실패: {}", e))?;
        self.push_log(format!("임시/로컬 저장 완료: {}", path.display()));
        Ok(text)
    }

    fn push_log(&mut self, msg: String) {
        let ts = Local::now().format("%H:%M:%S");
        self.logs.push(format!("[{}] {}", ts, msg));
        if self.logs.len() > 200 {
            self.logs.remove(0);
        }
    }

    fn apply_path_to_draft(&mut self, path: PathBuf) {
        match analyzer::analyze_local_path(&path) {
            Ok(summary) => {
                let today = Local::now().format("%Y-%m-%d").to_string();
                self.draft.id = summary.normalized_base.clone();
                self.draft.slug = summary.normalized_base.clone();
                self.draft.file_size = summary.file_size_display.clone();
                self.draft.file_size_bytes = summary.file_size_bytes;
                self.draft.format = summary.format.clone();
                self.draft.row_count = summary.row_count;
                self.draft.image_count = summary.image_count;
                self.draft.updated_at = today;
                self.draft.release_tag = format!("{}-v{}", self.draft.id, self.draft.version);

                if let Some(en) = self.draft.translations.get_mut("en") {
                    if en.title.trim().is_empty() {
                        en.title = summary.normalized_base.replace('-', " ");
                    }
                }
                self.draft_path = Some(path);
                self.draft_summary = Some(summary.clone());
                self.last_error_banner.clear();
                self.push_log(format!(
                    "자동 분석 완료: {} ({})",
                    summary.display_name, summary.file_size_display
                ));
            }
            Err(e) => {
                self.last_error_banner = format!("분석 실패: {}", e);
                self.push_log(self.last_error_banner.clone());
            }
        }
    }

    fn apply_path_to_selected(&mut self, path: PathBuf) {
        let Some(idx) = self.selected_dataset else {
            return;
        };
        match analyzer::analyze_local_path(&path) {
            Ok(summary) => {
                let today = Local::now().format("%Y-%m-%d").to_string();
                let ds = &mut self.datasets[idx];
                ds.file_size = summary.file_size_display.clone();
                ds.file_size_bytes = summary.file_size_bytes;
                ds.format = summary.format.clone();
                ds.updated_at = today;
                if summary.row_count.is_some() {
                    ds.row_count = summary.row_count;
                }
                if summary.image_count.is_some() {
                    ds.image_count = summary.image_count;
                }
                self.manage_path = Some(path);
                self.manage_summary = Some(summary.clone());
                self.last_error_banner.clear();
                self.push_log(format!(
                    "교체 대상 분석 완료: {} ({})",
                    summary.display_name, summary.file_size_display
                ));
            }
            Err(e) => {
                self.last_error_banner = format!("분석 실패: {}", e);
            }
        }
    }

    fn start_upload_and_publish(&mut self, is_new: bool) {
        if self.is_busy {
            return;
        }
        self.last_error_banner.clear();
        self.last_success_banner.clear();

        if let Err(msg) = self.validate_hf_connection() {
            self.last_error_banner = msg;
            self.tab = AdminTab::Settings;
            return;
        }

        let (mut ds, local_path, existing_idx) = if is_new {
            let Some(p) = self.draft_path.clone() else {
                self.last_error_banner = "STEP 1에서 데이터셋 파일 또는 폴더를 먼저 선택해 주세요.".to_string();
                return;
            };
            (self.draft.clone(), p, None)
        } else {
            let Some(idx) = self.selected_dataset else {
                return;
            };
            let Some(p) = self.manage_path.clone() else {
                self.last_error_banner = "업로드할 파일 또는 폴더를 먼저 선택해 주세요.".to_string();
                return;
            };
            (self.datasets[idx].clone(), p, Some(idx))
        };

        let ko_title = ds
            .translations
            .get("ko")
            .map(|t| t.title.trim().to_string())
            .unwrap_or_default();
        let ko_desc = ds
            .translations
            .get("ko")
            .map(|t| t.description.trim().to_string())
            .unwrap_or_default();
        if let Some(en) = ds.translations.get_mut("en") {
            if en.title.trim().is_empty() {
                en.title = if !ko_title.is_empty() { ko_title } else { ds.id.clone() };
            }
            if en.description.trim().is_empty() && !ko_desc.is_empty() {
                en.description = ko_desc;
            }
        }
        // Ensure programs only contain valid existing category IDs
        let valid_ids: Vec<String> = self.categories.iter().map(|c| c.id.clone()).collect();
        ds.programs.retain(|p| valid_ids.contains(p));
        if ds.programs.is_empty() {
            if let Some(first) = self.categories.first() {
                ds.programs.push(first.id.clone());
            }
        }
        if let Some(first) = ds.programs.first() {
            ds.category = first.clone();
        }
        if ds.release_tag.trim().is_empty() {
            ds.release_tag = format!("{}-v{}", ds.id, ds.version);
        }

        let hf_repo = self.hf_repo.trim().to_string();
        let hf_token = self.hf_token.trim().to_string();
        let tag = ds.release_tag.clone();
        let base_name = analyzer::normalize_slug(&ds.slug);
        let staging_dir = std::env::temp_dir()
            .join("kastle-dataset-admin")
            .join(&tag);

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_busy = true;
        self.progress_step = 1;
        self.progress_text = "1/3 단계: 파일 준비(폴더 압축) 및 SHA-256 계산 중...".to_string();

        thread::spawn(move || {
            let pkg = match analyzer::prepare_single_upload(&local_path, &staging_dir, &base_name, |m| {
                let _ = tx.send(WorkerEvent::Progress(1, m));
            }) {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            };

            let client = match github::build_client() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            };

            let remote_path = format!("{}/{}", tag, pkg.file_name);
            let _ = tx.send(WorkerEvent::Progress(
                2,
                format!(
                    "2/3 단계: Hugging Face 업로드 중 ({} / {})...",
                    pkg.file_name, pkg.size_display
                ),
            ));

            let tx_prog = tx.clone();
            let dl_url = match huggingface::upload_dataset_file(
                &client,
                &hf_repo,
                &hf_token,
                &pkg.upload_path,
                &remote_path,
                &pkg.sha256,
                |m| {
                    let _ = tx.send(WorkerEvent::Progress(2, m));
                },
                move |tp| {
                    let _ = tx_prog.send(WorkerEvent::UploadProgress(tp));
                },
            ) {
                Ok(u) => u,
                Err(e) => {
                    if pkg.cleanup_temp_file {
                        let _ = fs::remove_dir_all(&staging_dir);
                    }
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            };

            if pkg.cleanup_temp_file {
                let _ = fs::remove_dir_all(&staging_dir);
            }

            let file_entries = vec![FileEntry {
                name: pkg.file_name,
                url: dl_url.clone(),
                size: pkg.size_display.clone(),
                sha256: pkg.sha256,
            }];

            if let Some(idx) = existing_idx {
                let _ = tx.send(WorkerEvent::PublishUpdateDone {
                    dataset_index: idx,
                    file_size: pkg.size_display,
                    file_size_bytes: pkg.size_bytes,
                    format: pkg.format,
                    files: file_entries,
                    release_url: dl_url,
                });
            } else {
                ds.file_size = pkg.size_display;
                ds.file_size_bytes = pkg.size_bytes;
                ds.format = pkg.format;
                ds.files = file_entries;
                ds.split_archive = None;
                let _ = tx.send(WorkerEvent::PublishNewDone {
                    dataset: ds,
                    release_url: dl_url,
                });
            }
        });
    }

    fn start_commit_json(&mut self, repo_path: &'static str, json_content: String, msg: String) {
        if !self.is_github_connected() {
            self.last_success_banner =
                "로컬 JSON에 저장되었습니다. (GitHub PAT 연결 시 포털에 자동 반영됩니다.)".to_string();
            return;
        }
        let owner = self.github_owner.trim().to_string();
        let repo = self.github_repo.trim().to_string();
        let token = self.github_token.trim().to_string();

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_busy = true;
        self.progress_step = 3;
        self.progress_text = format!("3/3 단계: GitHub 포털에 {} 반영 중...", repo_path);

        thread::spawn(move || {
            let client = match github::build_client() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            };
            match github::commit_json_file(&client, &owner, &repo, &token, repo_path, &json_content, &msg) {
                Ok(()) => {
                    let _ = tx.send(WorkerEvent::CommitDone(format!(
                        "완료! {} 변경사항이 GitHub에 반영되었습니다. (1~2분 내 포털 자동 업데이트)",
                        repo_path
                    )));
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn register_draft_local_only(&mut self) {
        self.last_error_banner.clear();
        let mut ds = self.draft.clone();
        let ko_title = ds
            .translations
            .get("ko")
            .map(|t| t.title.trim().to_string())
            .unwrap_or_default();
        let ko_desc = ds
            .translations
            .get("ko")
            .map(|t| t.description.trim().to_string())
            .unwrap_or_default();
        if let Some(en) = ds.translations.get_mut("en") {
            if en.title.trim().is_empty() {
                en.title = if !ko_title.is_empty() { ko_title } else { ds.id.clone() };
            }
            if en.description.trim().is_empty() && !ko_desc.is_empty() {
                en.description = ko_desc;
            }
        }
        // Ensure programs only contain valid existing category IDs
        let valid_ids: Vec<String> = self.categories.iter().map(|c| c.id.clone()).collect();
        ds.programs.retain(|p| valid_ids.contains(p));
        if ds.programs.is_empty() {
            if let Some(first) = self.categories.first() {
                ds.programs.push(first.id.clone());
            }
        }
        if let Some(first) = ds.programs.first() {
            ds.category = first.clone();
        }
        if let Some(pos) = self.datasets.iter().position(|d| d.id == ds.id) {
            self.datasets[pos] = ds;
        } else {
            self.datasets.insert(0, ds);
        }
        match self.save_datasets_local() {
            Ok(_) => {
                self.dirty_datasets = true;
                self.pending_changes += 1;
                self.reset_draft();
                self.last_success_banner =
                    "목록에 등록되었습니다. 우측 상단 [포털에 반영하기] 버튼을 누르면 웹 포털에 최종 반영됩니다."
                        .to_string();
            }
            Err(e) => self.last_error_banner = e,
        }
    }

    fn start_sync_pending_to_github(&mut self) {
        if self.is_busy {
            return;
        }
        if !self.dirty_datasets && !self.dirty_categories && !self.dirty_notices {
            self.last_success_banner = "반영할 변경사항이 없습니다. 모두 최신 상태입니다.".to_string();
            return;
        }
        if let Err(msg) = self.validate_hf_connection() {
            self.last_error_banner = msg;
            self.tab = AdminTab::Settings;
            return;
        }

        let datasets_json = if self.dirty_datasets {
            match self.save_datasets_local() {
                Ok(t) => Some(t),
                Err(e) => {
                    self.last_error_banner = e;
                    return;
                }
            }
        } else {
            None
        };

        let categories_json = if self.dirty_categories {
            match self.save_categories_local() {
                Ok(t) => Some(t),
                Err(e) => {
                    self.last_error_banner = e;
                    return;
                }
            }
        } else {
            None
        };

        let notices_json = if self.dirty_notices {
            match self.save_notices_local() {
                Ok(t) => Some(t),
                Err(e) => {
                    self.last_error_banner = e;
                    return;
                }
            }
        } else {
            None
        };

        let owner = self.github_owner.trim().to_string();
        let repo = self.github_repo.trim().to_string();
        let token = self.github_token.trim().to_string();
        let count = self.pending_changes.max(1);

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_busy = true;
        self.progress_step = 3;
        self.progress_text = format!("GitHub 포털에 변경사항 {}건 반영 중...", count);

        thread::spawn(move || {
            let client = match github::build_client() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            };
            if let Some(cat_text) = categories_json {
                let _ = tx.send(WorkerEvent::Progress(3, "data/categories.json 커밋 중...".to_string()));
                if let Err(e) = github::commit_json_file(
                    &client,
                    &owner,
                    &repo,
                    &token,
                    "data/categories.json",
                    &cat_text,
                    "Update training programs (categories.json) via KASTLE Admin",
                ) {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            }
            if let Some(ds_text) = datasets_json {
                let _ = tx.send(WorkerEvent::Progress(3, "data/datasets.json 커밋 중...".to_string()));
                if let Err(e) = github::commit_json_file(
                    &client,
                    &owner,
                    &repo,
                    &token,
                    "data/datasets.json",
                    &ds_text,
                    &format!("Publish {} catalog change(s) via KASTLE Admin", count),
                ) {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            }
            if let Some(notice_text) = notices_json {
                let _ = tx.send(WorkerEvent::Progress(3, "data/notices.json 커밋 중...".to_string()));
                if let Err(e) = github::commit_json_file(
                    &client,
                    &owner,
                    &repo,
                    &token,
                    "data/notices.json",
                    &notice_text,
                    "Update portal notices (notices.json) via KASTLE Admin",
                ) {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            }
            let _ = tx.send(WorkerEvent::CommitDone(format!(
                "포털 반영 완료! ({}건 커밋됨 — 1~2분 내 GitHub Pages 자동 배포)",
                count
            )));
        });
    }

    fn start_gemini_translate(&mut self, target: TranslateTarget) {
        if self.is_busy {
            return;
        }
        self.last_error_banner.clear();
        let api_key = self.gemini_key.trim().to_string();
        if api_key.is_empty() {
            self.last_error_banner =
                "Gemini API 키가 필요합니다. 상단 [연결 설정]에서 무료 API 키를 입력해 주세요.".to_string();
            self.tab = AdminTab::Settings;
            return;
        }

        let (title_ko, desc_ko, kind) = match target {
            TranslateTarget::Draft => {
                let ko = self.draft.translations.get("ko");
                (
                    ko.map(|t| t.title.clone()).unwrap_or_default(),
                    ko.map(|t| t.description.clone()).unwrap_or_default(),
                    "dataset",
                )
            }
            TranslateTarget::Dataset(idx) => {
                let Some(ds) = self.datasets.get(idx) else { return };
                let ko = ds.translations.get("ko");
                (
                    ko.map(|t| t.title.clone()).unwrap_or_default(),
                    ko.map(|t| t.description.clone()).unwrap_or_default(),
                    "dataset",
                )
            }
            TranslateTarget::Program(idx) => {
                let Some(cat) = self.categories.get(idx) else { return };
                let ko = cat.translations.get("ko");
                (
                    ko.map(|t| t.name.clone()).unwrap_or_default(),
                    ko.map(|t| t.description.clone()).unwrap_or_default(),
                    "training program category",
                )
            }
            TranslateTarget::Notice(idx) => {
                let Some(notice) = self.notices.get(idx) else { return };
                let ko = notice.translations.get("ko");
                (
                    ko.map(|t| t.title.clone()).unwrap_or_default(),
                    ko.map(|t| t.content.clone()).unwrap_or_default(),
                    "portal announcement notice",
                )
            }
        };

        if title_ko.trim().is_empty() && desc_ko.trim().is_empty() {
            self.last_error_banner = "먼저 한국어(ko) 탭에 이름 또는 간단 설명을 입력해 주세요.".to_string();
            return;
        }

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_busy = true;
        self.upload_progress = None;
        self.progress_text = "Gemini API로 4개 언어(영어·간체·번체·일본어) 자동 번역 중...".to_string();

        thread::spawn(move || {
            match translate::translate_ko_with_gemini(&api_key, &title_ko, &desc_ko, kind) {
                Ok(results) => {
                    let _ = tx.send(WorkerEvent::TranslateDone { target, results });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn trigger_deploy_status_check(&mut self) {
        if self.deploy_rx.is_some()
            || self.github_owner.trim().is_empty()
            || self.github_repo.trim().is_empty()
        {
            return;
        }
        let owner = self.github_owner.trim().to_string();
        let repo = self.github_repo.trim().to_string();
        let token = self.github_token.trim().to_string();
        let (tx, rx) = mpsc::channel();
        self.deploy_rx = Some(rx);
        self.last_deploy_poll = Some(Instant::now());

        thread::spawn(move || {
            let res = github::build_client()
                .and_then(|c| github::fetch_latest_deploy_status(&c, &owner, &repo, &token));
            let _ = tx.send(res);
        });
    }

    fn poll_deploy_status(&mut self) {
        if let Some(rx) = &self.deploy_rx {
            if let Ok(res) = rx.try_recv() {
                self.deploy_rx = None;
                match res {
                    Ok(st) => {
                        if st.status == "completed" {
                            if st.conclusion == "success" {
                                self.deploy_state = 2;
                                self.deploy_label = "● 배포 완료".to_string();
                                self.deploy_poll_until = None;
                            } else {
                                self.deploy_state = 3;
                                self.deploy_label = format!("● 배포 실패 ({})", st.conclusion);
                                self.deploy_poll_until = None;
                            }
                        } else {
                            self.deploy_state = 1;
                            self.deploy_label = "● 배포 중...".to_string();
                        }
                    }
                    Err(_) => {
                        self.deploy_state = 0;
                        self.deploy_label = "● 배포 상태 확인".to_string();
                    }
                }
            }
        }

        if let Some(until) = self.deploy_poll_until {
            if Instant::now() < until {
                let due = self
                    .last_deploy_poll
                    .map(|t| t.elapsed() >= Duration::from_secs(5))
                    .unwrap_or(true);
                if due {
                    self.trigger_deploy_status_check();
                }
            } else {
                self.deploy_poll_until = None;
            }
        }
    }

    fn open_portal_in_browser(&self) {
        let owner = if self.github_owner.trim().is_empty() {
            "t6300k"
        } else {
            self.github_owner.trim()
        };
        let repo = if self.github_repo.trim().is_empty() {
            "kastle_data"
        } else {
            self.github_repo.trim()
        };
        let url = format!("https://{}.github.io/{}/ko/", owner, repo);
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &url])
                .spawn();
        }
    }

    fn poll_worker(&mut self) {
        let mut finished = false;
        let mut events = Vec::new();

        if let Some(rx) = &self.worker_rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }

        for ev in events {
            match ev {
                WorkerEvent::Progress(step, m) => {
                    self.progress_step = step;
                    self.progress_text = m.clone();
                    self.push_log(m);
                }
                WorkerEvent::UploadProgress(tp) => {
                    self.upload_progress = Some(tp);
                }
                WorkerEvent::TranslateDone { target, results } => {
                    match target {
                        TranslateTarget::Draft => {
                            for (lang, pair) in &results {
                                let tr = self.draft.translations.entry(lang.clone()).or_default();
                                if !pair.title.trim().is_empty() {
                                    tr.title = pair.title.trim().to_string();
                                }
                                if !pair.description.trim().is_empty() {
                                    tr.description = pair.description.trim().to_string();
                                }
                            }
                        }
                        TranslateTarget::Dataset(idx) => {
                            if let Some(ds) = self.datasets.get_mut(idx) {
                                for (lang, pair) in &results {
                                    let tr = ds.translations.entry(lang.clone()).or_default();
                                    if !pair.title.trim().is_empty() {
                                        tr.title = pair.title.trim().to_string();
                                    }
                                    if !pair.description.trim().is_empty() {
                                        tr.description = pair.description.trim().to_string();
                                    }
                                }
                            }
                        }
                        TranslateTarget::Program(idx) => {
                            if let Some(cat) = self.categories.get_mut(idx) {
                                for (lang, pair) in &results {
                                    let tr = cat.translations.entry(lang.clone()).or_default();
                                    if !pair.title.trim().is_empty() {
                                        tr.name = pair.title.trim().to_string();
                                    }
                                    if !pair.description.trim().is_empty() {
                                        tr.description = pair.description.trim().to_string();
                                    }
                                }
                            }
                        }
                        TranslateTarget::Notice(idx) => {
                            if let Some(notice) = self.notices.get_mut(idx) {
                                for (lang, pair) in &results {
                                    let tr = notice.translations.entry(lang.clone()).or_default();
                                    if !pair.title.trim().is_empty() {
                                        tr.title = pair.title.trim().to_string();
                                    }
                                    if !pair.description.trim().is_empty() {
                                        tr.content = pair.description.trim().to_string();
                                    }
                                }
                            }
                        }
                    }
                    self.last_success_banner =
                        "Gemini 자동 번역 완료! (영어 · 简体中文 · 繁體中文 · 日本語 채워짐)".to_string();
                    self.push_log(self.last_success_banner.clone());
                    finished = true;
                }
                WorkerEvent::PublishNewDone { dataset, release_url } => {
                    if let Some(pos) = self.datasets.iter().position(|d| d.id == dataset.id) {
                        self.datasets[pos] = dataset;
                    } else {
                        self.datasets.insert(0, dataset);
                    }
                    self.upload_progress = None;
                    self.push_log(format!("Hugging Face 업로드 완료: {}", release_url));
                    self.reset_draft();
                    match self.save_datasets_local() {
                        Ok(_) => {
                            self.dirty_datasets = true;
                            self.pending_changes += 1;
                            self.progress_step = 3;
                            self.last_success_banner =
                                "파일 업로드 및 목록 등록 완료! 상단 [포털에 반영하기] 버튼을 눌러 최종 반영하세요."
                                    .to_string();
                        }
                        Err(e) => self.last_error_banner = e,
                    }
                    finished = true;
                }
                WorkerEvent::PublishUpdateDone {
                    dataset_index,
                    file_size,
                    file_size_bytes,
                    format,
                    files,
                    release_url,
                } => {
                    if let Some(ds) = self.datasets.get_mut(dataset_index) {
                        ds.file_size = file_size;
                        ds.file_size_bytes = file_size_bytes;
                        ds.format = format;
                        ds.files = files;
                        ds.split_archive = None;
                    }
                    self.upload_progress = None;
                    self.manage_path = None;
                    self.manage_summary = None;
                    self.push_log(format!("Hugging Face 파일 업데이트 완료: {}", release_url));
                    match self.save_datasets_local() {
                        Ok(_) => {
                            self.dirty_datasets = true;
                            self.pending_changes += 1;
                            self.last_success_banner =
                                "Hugging Face 업로드 및 저장 완료! 상단 [포털에 반영하기] 버튼을 눌러 웹에 반영하세요."
                                    .to_string();
                        }
                        Err(e) => self.last_error_banner = e,
                    }
                    finished = true;
                }
                WorkerEvent::CommitDone(msg) => {
                    self.dirty_datasets = false;
                    self.dirty_categories = false;
                    self.dirty_notices = false;
                    self.pending_changes = 0;
                    self.upload_progress = None;
                    self.progress_step = 4;
                    self.progress_text = msg.clone();
                    self.last_success_banner = msg.clone();
                    self.push_log(msg);
                    // Start automatic deploy status polling for 3 minutes
                    self.deploy_state = 1;
                    self.deploy_label = "● 배포 중...".to_string();
                    self.deploy_poll_until = Some(Instant::now() + Duration::from_secs(180));
                    self.last_deploy_poll = None;
                    finished = true;
                }
                WorkerEvent::Error(err) => {
                    self.progress_step = 0;
                    self.upload_progress = None;
                    self.last_error_banner = err.clone();
                    self.push_log(format!("[ERROR] {}", err));
                    finished = true;
                }
            }
        }

        if finished {
            self.is_busy = false;
            self.worker_rx = None;
        }
    }
}

impl eframe::App for KastleAdminApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        self.poll_deploy_status();
        if self.is_busy || self.deploy_rx.is_some() || self.deploy_poll_until.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }

        // Global drag-and-drop (supports both files AND folders)
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(first_path) = dropped.into_iter().next() {
            if !self.is_busy {
                if self.tab == AdminTab::ManageDatasets && self.selected_dataset.is_some() {
                    self.apply_path_to_selected(first_path);
                } else {
                    self.tab = AdminTab::QuickUpload;
                    self.apply_path_to_draft(first_path);
                }
            }
        }

        // Modern White Top Bar
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                    .inner_margin(Margin::symmetric(20.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Brand mark (Official KASTLE logo + Deep Navy wordmark)
                    if let Some(tex) = &self.logo_texture {
                        ui.add(egui::Image::new((tex.id(), Vec2::new(26.0, 28.0))));
                    }
                    ui.label(RichText::new("KASTLE").strong().size(17.5).color(BRAND_NAVY));
                    ui.label(RichText::new("Dataset Admin").color(TEXT_SECONDARY).size(13.5));
                    ui.add_space(16.0);

                    nav_pill(ui, &mut self.tab, AdminTab::QuickUpload, "새 데이터셋 올리기");
                    nav_pill(
                        ui,
                        &mut self.tab,
                        AdminTab::ManageDatasets,
                        &format!("데이터셋 관리 ({})", self.datasets.len()),
                    );
                    nav_pill(
                        ui,
                        &mut self.tab,
                        AdminTab::ManagePrograms,
                        &format!("교육 과정 ({})", self.categories.len()),
                    );
                    nav_pill(
                        ui,
                        &mut self.tab,
                        AdminTab::ManageNotices,
                        &format!("공지사항 ({})", self.notices.len()),
                    );
                    let settings_tab_label = if self.is_all_connected() {
                        "연결 설정"
                    } else {
                        "● 연결 설정"
                    };
                    nav_pill(ui, &mut self.tab, AdminTab::Settings, settings_tab_label);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Primary/Secondary Action buttons on the far right
                        if ui.add(secondary_button("포털 열기 ↗", 32.0)).clicked() {
                            self.open_portal_in_browser();
                        }

                        ui.add_space(6.0);

                        let has_pending = self.dirty_datasets || self.dirty_categories || self.dirty_notices;
                        if has_pending {
                            let sync_label = format!("포털에 반영 ({}건)", self.pending_changes.max(1));
                            if ui.add_enabled(!self.is_busy, primary_button(&sync_label, 32.0)).clicked() {
                                self.start_sync_pending_to_github();
                            }
                            ui.add_space(8.0);
                        }

                        // Subtle divider between action buttons and status indicators
                        ui.separator();
                        ui.add_space(4.0);

                        // Status indicators (non-pill inline indicators, visually distinct from buttons)
                        let dfg = match self.deploy_state {
                            1 => BRAND_BLUE,
                            2 => SUCCESS_GREEN,
                            3 => DANGER_RED,
                            _ => TEXT_SECONDARY,
                        };
                        let deploy_resp = ui
                            .add(
                                egui::Label::new(RichText::new(&self.deploy_label).color(dfg).size(12.0).strong())
                                    .sense(egui::Sense::click()),
                            )
                            .on_hover_text("클릭해 GitHub Pages 배포 상태 새로고침");
                        if deploy_resp.clicked() {
                            self.trigger_deploy_status_check();
                        }

                        if !has_pending {
                            ui.add_space(8.0);
                            ui.label(RichText::new("✓ 모두 반영됨").color(TEXT_SECONDARY).size(12.0));
                        }
                    });
                });
            });

        // Clean Bottom Status Footer
        egui::TopBottomPanel::bottom("status_footer")
            .frame(
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                    .inner_margin(Margin::symmetric(20.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.is_busy {
                        ui.spinner();
                        if let Some(tp) = &self.upload_progress {
                            let pct = if tp.total_bytes > 0 {
                                (tp.uploaded_bytes as f32 / tp.total_bytes as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let bar_text = format!(
                                "{:.1}% · {} / {} · {:.1} MB/s · {}",
                                pct * 100.0,
                                analyzer::format_bytes(tp.uploaded_bytes),
                                analyzer::format_bytes(tp.total_bytes),
                                tp.speed_mbps,
                                format_eta(tp.eta_secs)
                            );
                            ui.add(
                                egui::ProgressBar::new(pct)
                                    .desired_width(420.0)
                                    .text(bar_text)
                                    .animate(true),
                            );
                        } else {
                            ui.label(RichText::new(&self.progress_text).color(BRAND_BLUE).strong());
                        }
                    } else if !self.last_error_banner.is_empty() {
                        ui.label(
                            RichText::new(format!("오류: {}", self.last_error_banner))
                                .color(DANGER_RED)
                                .strong(),
                        );
                    } else if !self.last_success_banner.is_empty() {
                        ui.label(RichText::new(&self.last_success_banner).color(SUCCESS_GREEN).strong());
                    } else {
                        let hint = match self.tab {
                            AdminTab::QuickUpload => "파일 또는 폴더를 창으로 드래그 앤 드롭하면 바로 메타데이터가 추출됩니다.",
                            AdminTab::ManageDatasets => "좌측 목록에서 데이터셋을 선택해 정보를 수정하거나 ▲/▼ 버튼으로 순서를 변경할 수 있습니다.",
                            AdminTab::ManagePrograms => "교육 과정을 추가·수정하거나 ▲/▼ 버튼으로 포털 표시 순서를 조정할 수 있습니다.",
                            AdminTab::ManageNotices => "공지사항을 등록·수정하고 상단 [포털에 반영]을 누르면 웹 포털 상단에 즉시 표시됩니다.",
                            AdminTab::Settings => "연결 토큰과 API 키는 Windows DPAPI로 암호화되어 이 PC에만 안전하게 저장됩니다.",
                        };
                        ui.label(RichText::new(hint).color(TEXT_SECONDARY).size(12.5));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let log_label = if self.show_logs { "로그 닫기 ▾" } else { "작업 로그 ▴" };
                        if ui.add(secondary_button(log_label, 26.0)).clicked() {
                            self.show_logs = !self.show_logs;
                        }
                    });
                });

                if self.show_logs {
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(SUBTLE_BG)
                        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(110.0)
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    for line in &self.logs {
                                        ui.label(RichText::new(line).monospace().size(11.5).color(TEXT_SECONDARY));
                                    }
                                });
                        });
                }
            });

        // Main Slate-100 Canvas
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(CANVAS_BG)
                    .inner_margin(Margin::symmetric(24.0, 20.0)),
            )
            .show(ctx, |ui| match self.tab {
                AdminTab::QuickUpload => self.render_quick_upload(ui),
                AdminTab::ManageDatasets => self.render_manage_datasets(ui),
                AdminTab::ManagePrograms => self.render_manage_programs(ui),
                AdminTab::ManageNotices => self.render_manage_notices(ui),
                AdminTab::Settings => self.render_settings(ui),
            });
    }
}

impl KastleAdminApp {
    fn render_quick_upload(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let left_w = (total_w * 0.37).clamp(340.0, 410.0);

        egui::SidePanel::left("quick_left_col")
            .resizable(false)
            .exact_width(left_w)
            .frame(egui::Frame::none())
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("quick_left_scroll").show(ui, |ui| {
                    // STEP 1 Card
                    white_card(ui, "STEP 1", "파일 / 폴더 선택", |ui| {
                        egui::Frame::none()
                            .fill(if self.draft_summary.is_some() { BRAND_BLUE_SOFT } else { SUBTLE_BG })
                            .stroke(Stroke::new(
                                1.2_f32,
                                if self.draft_summary.is_some() { BRAND_BLUE_BORDER } else { BORDER_STRONG },
                            ))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(16.0)
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("파일 또는 폴더를 선택하거나\n여기로 끌어다 놓으세요")
                                            .strong()
                                            .size(13.5)
                                            .color(TEXT_DARK),
                                    );
                                    ui.add_space(12.0);
                                    let half_w = ((ui.available_width() - 8.0) * 0.5).max(100.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(
                                                !self.is_busy,
                                                primary_button("파일 선택", 36.0).min_size(Vec2::new(half_w, 36.0)),
                                            )
                                            .clicked()
                                        {
                                            if let Some(p) = rfd::FileDialog::new().pick_file() {
                                                self.apply_path_to_draft(p);
                                            }
                                        }
                                        if ui
                                            .add_enabled(
                                                !self.is_busy,
                                                outline_blue_button("폴더 선택", 36.0).min_size(Vec2::new(half_w, 36.0)),
                                            )
                                            .clicked()
                                        {
                                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                                self.apply_path_to_draft(p);
                                            }
                                        }
                                    });
                                });
                            });

                        if let Some(summary) = &self.draft_summary {
                            ui.add_space(12.0);
                            egui::Grid::new("summary_kv_grid")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .striped(true)
                                .show(ui, |ui| {
                                    ui.label(RichText::new("대상").color(TEXT_SECONDARY));
                                    ui.label(RichText::new(&summary.display_name).strong());
                                    ui.end_row();

                                    ui.label(RichText::new("용량").color(TEXT_SECONDARY));
                                    ui.label(RichText::new(&summary.file_size_display).strong());
                                    ui.end_row();

                                    ui.label(RichText::new("형식").color(TEXT_SECONDARY));
                                    ui.label(summary.format.join(", "));
                                    ui.end_row();

                                    if let Some(r) = summary.row_count {
                                        ui.label(RichText::new("행 수").color(TEXT_SECONDARY));
                                        ui.label(format!("{}행", r));
                                        ui.end_row();
                                    }
                                    if let Some(c) = summary.image_count {
                                        ui.label(RichText::new("이미지 수").color(TEXT_SECONDARY));
                                        ui.label(format!("{}장", c));
                                        ui.end_row();
                                    }

                                    ui.label(RichText::new("업로드 방식").color(TEXT_SECONDARY));
                                    if summary.is_directory {
                                        ui.label(
                                            RichText::new("자동 ZIP 압축 → Hugging Face 단일 업로드")
                                                .color(BRAND_BLUE)
                                                .strong(),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new("Hugging Face 단일 파일 업로드 (분할 없음)")
                                                .color(SUCCESS_GREEN)
                                                .strong(),
                                        );
                                    }
                                    ui.end_row();
                                });
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(Margin {
                left: 16.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            }))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("quick_right_scroll").show(ui, |ui| {
                    // STEP 2 Card (Aligned Form)
                    white_card(ui, "STEP 2", "데이터셋 정보 입력", |ui| {
                        // 2-1. Uniform 2-column grid for Training Programs
                        ui.label(RichText::new("소속 교육 과정 (다중 선택)").strong().color(TEXT_DARK));
                        ui.add_space(4.0);
                        let col_w = ((ui.available_width() - 10.0) * 0.5).max(140.0);
                        egui::Grid::new("draft_programs_grid")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                for (idx, cat) in self.categories.iter().enumerate() {
                                    let selected = self.draft.programs.contains(&cat.id);
                                    if toggle_chip_sized(ui, &cat.display_name(), selected, col_w).clicked() {
                                        if selected {
                                            self.draft.programs.retain(|p| p != &cat.id);
                                        } else {
                                            self.draft.programs.push(cat.id.clone());
                                        }
                                        if let Some(first) = self.draft.programs.first() {
                                            self.draft.category = first.clone();
                                        }
                                    }
                                    if idx % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });

                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // 2-2. 5-Language Name & Short Description + Gemini Auto Translate
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("다국어 이름 및 간단 설명").strong().color(TEXT_DARK));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add_enabled(!self.is_busy, outline_blue_button("한국어 → 4개 언어 자동 번역", 28.0))
                                    .clicked()
                                {
                                    self.start_gemini_translate(TranslateTarget::Draft);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        let tab_w = ((ui.available_width() - 24.0) / 5.0).max(68.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (i, code) in LANG_CODES.iter().enumerate() {
                                if lang_chip_sized(ui, lang_label(code), self.draft_lang_tab == i, tab_w).clicked() {
                                    self.draft_lang_tab = i;
                                }
                            }
                        });

                        ui.add_space(10.0);
                        let lang_code = LANG_CODES[self.draft_lang_tab];
                        let tr = self.draft.translations.entry(lang_code.to_string()).or_default();
                        ui.label(RichText::new(format!("데이터셋 이름 ({})", lang_code)).size(12.5).color(TEXT_SECONDARY));
                        ui.add(
                            egui::TextEdit::singleline(&mut tr.title)
                                .hint_text("예: 금속 표면 분류 데이터셋")
                                .margin(Vec2::new(10.0, 8.0))
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("간단 설명 ({})", lang_code)).size(12.5).color(TEXT_SECONDARY));
                        ui.add(
                            egui::TextEdit::singleline(&mut tr.description)
                                .hint_text("예: 산업용 금속 표면 불량 분류 이미지 데이터셋입니다.")
                                .margin(Vec2::new(10.0, 8.0))
                                .desired_width(f32::INFINITY),
                        );

                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // 2-3. Uniform 3-column Basic Settings
                        ui.columns(3, |cols| {
                            cols[0].label(RichText::new("공개 설정").size(12.5).color(TEXT_SECONDARY));
                            egui::ComboBox::from_id_salt("draft_status")
                                .width(cols[0].available_width() - 8.0)
                                .selected_text(if self.draft.status == "published" {
                                    "바로 공개"
                                } else {
                                    "비공개 (초안)"
                                })
                                .show_ui(&mut cols[0], |ui| {
                                    ui.selectable_value(&mut self.draft.status, "published".to_string(), "바로 공개");
                                    ui.selectable_value(&mut self.draft.status, "draft".to_string(), "비공개 (초안)");
                                });

                            cols[1].label(RichText::new("버전").size(12.5).color(TEXT_SECONDARY));
                            if cols[1]
                                .add(
                                    egui::TextEdit::singleline(&mut self.draft.version)
                                        .margin(Vec2::new(10.0, 6.0))
                                        .desired_width(cols[1].available_width() - 8.0),
                                )
                                .changed()
                            {
                                self.draft.release_tag = format!("{}-v{}", self.draft.id, self.draft.version);
                            }

                            cols[2].label(RichText::new("배지 · 노출").size(12.5).color(TEXT_SECONDARY));
                            let half_chip = ((cols[2].available_width() - 6.0) * 0.5).max(80.0);
                            cols[2].horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if toggle_chip_sized(ui, "상단 고정", self.draft.pinned, half_chip).clicked() {
                                    self.draft.pinned = !self.draft.pinned;
                                }
                                if toggle_chip_sized(ui, "추천", self.draft.featured, half_chip).clicked() {
                                    self.draft.featured = !self.draft.featured;
                                }
                            });
                        });
                    });

                    ui.add_space(14.0);

                    // STEP 3 Card (Unidirectional flow: STEP 1 left -> STEP 2 right top -> STEP 3 right bottom)
                    white_card(ui, "STEP 3", "등록 → 포털 반영", |ui| {
                        let has_file = self.draft_path.is_some();
                        let can_upload = !self.is_busy && has_file;
                        let full_w = ui.available_width();
                        let upload_reg_btn = if can_upload {
                            primary_button("1. 파일 업로드 및 목록 등록", 42.0).min_size(Vec2::new(full_w, 42.0))
                        } else {
                            egui::Button::new(
                                RichText::new("1. 파일 업로드 및 목록 등록 (STEP 1에서 파일/폴더 선택 필요)")
                                    .color(DISABLED_TEXT)
                                    .strong()
                                    .size(13.5),
                            )
                            .fill(DISABLED_BG)
                            .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(full_w, 42.0))
                        };
                        if ui.add_enabled(can_upload, upload_reg_btn).clicked() {
                            self.start_upload_and_publish(true);
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let half_w = ((full_w - 10.0) * 0.5).max(120.0);
                            if ui
                                .add_enabled(
                                    !self.is_busy,
                                    outline_blue_button("목록만 임시 등록", 34.0).min_size(Vec2::new(half_w, 34.0)),
                                )
                                .clicked()
                            {
                                self.register_draft_local_only();
                            }
                            if ui
                                .add_enabled(
                                    !self.is_busy,
                                    secondary_button("입력 초기화", 34.0).min_size(Vec2::new(half_w, 34.0)),
                                )
                                .clicked()
                            {
                                self.reset_draft();
                            }
                        });

                        let has_pending = self.dirty_datasets || self.dirty_categories || self.dirty_notices;
                        if has_pending {
                            ui.add_space(10.0);
                            let apply_btn = egui::Button::new(
                                RichText::new(format!(
                                    "2. 포털에 최종 반영하기 ({}건 대기)",
                                    self.pending_changes.max(1)
                                ))
                                .color(Color32::WHITE)
                                .strong()
                                .size(14.0),
                            )
                            .fill(SUCCESS_GREEN)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(full_w, 42.0));
                            if ui.add_enabled(!self.is_busy, apply_btn).clicked() {
                                self.start_sync_pending_to_github();
                            }
                        }

                        if let Some(tp) = &self.upload_progress {
                            ui.add_space(10.0);
                            let pct = if tp.total_bytes > 0 {
                                (tp.uploaded_bytes as f32 / tp.total_bytes as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            ui.add(
                                egui::ProgressBar::new(pct)
                                    .desired_width(full_w)
                                    .text(format!("{:.1}%", pct * 100.0))
                                    .animate(true),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} / {} · {:.1} MB/s · {}",
                                    analyzer::format_bytes(tp.uploaded_bytes),
                                    analyzer::format_bytes(tp.total_bytes),
                                    tp.speed_mbps,
                                    format_eta(tp.eta_secs)
                                ))
                                .size(12.0)
                                .color(BRAND_BLUE),
                            );
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (num, label) in [
                                (1u8, "1. 압축 · SHA-256"),
                                (2u8, "2. Hugging Face 업로드"),
                                (3u8, "3. 포털에 반영"),
                            ] {
                                let (prefix, color) = if self.progress_step > num {
                                    ("✓", SUCCESS_GREEN)
                                } else if self.progress_step == num {
                                    ("●", BRAND_BLUE)
                                } else {
                                    ("○", TEXT_SECONDARY)
                                };
                                ui.label(RichText::new(format!("{} {}", prefix, label)).color(color).size(12.5));
                                ui.add_space(10.0);
                            }
                        });
                    });
                });
            });
    }

    fn render_manage_datasets(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("manage_list_panel")
            .resizable(true)
            .default_width(290.0)
            .frame(
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(14.0),
            )
            .show_inside(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("데이터셋 검색...")
                        .margin(Vec2::new(10.0, 7.0))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);
                let q = self.search_query.trim().to_lowercase();
                let mut move_action: Option<(usize, usize)> = None;
                let total_ds = self.datasets.len();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, ds) in self.datasets.iter().enumerate() {
                        let title = ds.display_title();
                        if !q.is_empty()
                            && !ds.id.to_lowercase().contains(&q)
                            && !title.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        let selected = self.selected_dataset == Some(i);
                        let is_pub = ds.status == "published";
                        let has_url = ds.files.iter().any(|f| !f.url.is_empty());

                        let resp = egui::Frame::none()
                            .fill(if selected { BRAND_BLUE_SOFT } else { CARD_BG })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if selected { BRAND_BLUE_BORDER } else { BORDER_LIGHT },
                            ))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(if is_pub { "공개" } else { "비공개" })
                                            .size(11.0)
                                            .strong()
                                            .color(if is_pub { SUCCESS_GREEN } else { WARN_AMBER }),
                                    );
                                    if ds.pinned {
                                        ui.label(RichText::new("· 상단 고정").size(11.0).strong().color(BRAND_BLUE));
                                    }
                                    if !has_url {
                                        ui.label(RichText::new("· 미업로드").size(11.0).color(TEXT_SECONDARY));
                                    }
                                    if q.is_empty() {
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui
                                                .add_enabled(i + 1 < total_ds, egui::Button::new("▼").small())
                                                .clicked()
                                            {
                                                move_action = Some((i, i + 1));
                                            }
                                            if ui
                                                .add_enabled(i > 0, egui::Button::new("▲").small())
                                                .clicked()
                                            {
                                                move_action = Some((i, i - 1));
                                            }
                                        });
                                    }
                                });
                                ui.label(RichText::new(&title).strong().size(13.5).color(TEXT_DARK));
                                ui.label(RichText::new(format!("{} · v{}", ds.id, ds.version)).size(11.5).color(TEXT_SECONDARY));
                            })
                            .response
                            .interact(egui::Sense::click());

                        if resp.clicked() {
                            self.selected_dataset = Some(i);
                            self.manage_path = None;
                            self.manage_summary = None;
                        }
                        ui.add_space(6.0);
                    }
                });
                if let Some((from, to)) = move_action {
                    self.datasets.swap(from, to);
                    if self.selected_dataset == Some(from) {
                        self.selected_dataset = Some(to);
                    } else if self.selected_dataset == Some(to) {
                        self.selected_dataset = Some(from);
                    }
                    if self.save_datasets_local().is_ok() {
                        self.dirty_datasets = true;
                        self.pending_changes += 1;
                        self.last_success_banner =
                            "데이터셋 순서가 변경되었습니다. [포털에 반영]을 누르면 웹에 적용됩니다.".to_string();
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(Margin {
                left: 16.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            }))
            .show_inside(ui, |ui| {
                let Some(idx) = self.selected_dataset else {
                    ui.label("왼쪽 목록에서 데이터셋을 선택하세요.");
                    return;
                };
                if idx >= self.datasets.len() {
                    return;
                }

                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(self.datasets[idx].display_title())
                                .strong()
                                .size(19.0)
                                .color(BRAND_NAVY),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let is_pub = self.datasets[idx].status == "published";
                            let (st_txt, st_fg, st_bg) = if is_pub {
                                ("공개 중", SUCCESS_GREEN, SUCCESS_BG)
                            } else {
                                ("비공개 (초안)", WARN_AMBER, WARN_BG)
                            };
                            info_chip(ui, st_txt, st_fg, st_bg);
                            ui.add_space(4.0);
                            let toggle_label = if is_pub { "비공개로 전환" } else { "공개로 전환" };
                            if ui.add(secondary_button(toggle_label, 30.0)).clicked() {
                                self.datasets[idx].status = if is_pub { "draft" } else { "published" }.to_string();
                            }
                        });
                    });
                    ui.add_space(14.0);

                    white_card(ui, "파일 / 폴더 업로드", "실제 파일 또는 폴더 업로드 · 새 버전 교체", |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!self.is_busy, secondary_button("파일 선택", 34.0).min_size(Vec2::new(104.0, 34.0)))
                                .clicked()
                            {
                                if let Some(p) = rfd::FileDialog::new().pick_file() {
                                    self.apply_path_to_selected(p);
                                }
                            }
                            if ui
                                .add_enabled(!self.is_busy, outline_blue_button("폴더 선택", 34.0).min_size(Vec2::new(104.0, 34.0)))
                                .clicked()
                            {
                                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                    self.apply_path_to_selected(p);
                                }
                            }
                            if self.manage_path.is_some() {
                                if ui
                                    .add_enabled(!self.is_busy, primary_button("Hugging Face에 업로드 + 등록", 34.0))
                                    .clicked()
                                {
                                    self.start_upload_and_publish(false);
                                }
                            }
                        });
                        if let Some(s) = &self.manage_summary {
                            ui.add_space(6.0);
                            info_chip(
                                ui,
                                &format!(
                                    "선택됨: {} ({}) · Hugging Face 단일 업로드",
                                    s.display_name, s.file_size_display
                                ),
                                BRAND_BLUE,
                                BRAND_BLUE_SOFT,
                            );
                        }
                        let files = &self.datasets[idx].files;
                        if !files.is_empty() {
                            ui.add_space(6.0);
                            for f in files {
                                let (fg, bg, st) = if f.url.is_empty() {
                                    (WARN_AMBER, WARN_BG, "미업로드")
                                } else {
                                    (SUCCESS_GREEN, SUCCESS_BG, "업로드 완료")
                                };
                                ui.horizontal_wrapped(|ui| {
                                    info_chip(ui, st, fg, bg);
                                    ui.label(RichText::new(format!("{} ({})", f.name, f.size)).color(TEXT_DARK));
                                });
                            }
                        }
                    });

                    ui.add_space(12.0);

                    white_card(ui, "정보 수정", "소속 교육 과정 · 다국어 이름 및 간단 설명", |ui| {
                        // 1. Training Programs first (same order as Quick Upload)
                        ui.label(RichText::new("소속 교육 과정 (다중 선택)").strong().color(TEXT_DARK));
                        ui.add_space(4.0);
                        let col_w = ((ui.available_width() - 10.0) * 0.5).max(140.0);
                        {
                            let ds = &mut self.datasets[idx];
                            egui::Grid::new("manage_programs_grid")
                                .num_columns(2)
                                .spacing([10.0, 8.0])
                                .show(ui, |ui| {
                                    for (cidx, cat) in self.categories.iter().enumerate() {
                                        let selected = ds.programs.contains(&cat.id);
                                        if toggle_chip_sized(ui, &cat.display_name(), selected, col_w).clicked() {
                                            if selected {
                                                ds.programs.retain(|p| p != &cat.id);
                                            } else {
                                                ds.programs.push(cat.id.clone());
                                            }
                                            if let Some(first) = ds.programs.first() {
                                                ds.category = first.clone();
                                            }
                                        }
                                        if cidx % 2 == 1 {
                                            ui.end_row();
                                        }
                                    }
                                });
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // 2. Multilingual Name & Short Description
                        let mut request_translate = false;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("다국어 이름 및 간단 설명").strong().color(TEXT_DARK));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add_enabled(!self.is_busy, outline_blue_button("한국어 → 4개 언어 자동 번역", 28.0))
                                    .clicked()
                                {
                                    request_translate = true;
                                }
                            });
                        });
                        if request_translate {
                            self.start_gemini_translate(TranslateTarget::Dataset(idx));
                        }
                        ui.add_space(6.0);
                        let tab_w = ((ui.available_width() - 24.0) / 5.0).max(64.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (i, code) in LANG_CODES.iter().enumerate() {
                                if lang_chip_sized(ui, lang_label(code), self.manage_lang_tab == i, tab_w).clicked() {
                                    self.manage_lang_tab = i;
                                }
                            }
                        });
                        ui.add_space(10.0);
                        let lang_code = LANG_CODES[self.manage_lang_tab];
                        let ds = &mut self.datasets[idx];
                        let tr = ds.translations.entry(lang_code.to_string()).or_default();
                        ui.label(RichText::new(format!("데이터셋 이름 ({})", lang_code)).size(12.5).color(TEXT_SECONDARY));
                        ui.add(
                            egui::TextEdit::singleline(&mut tr.title)
                                .margin(Vec2::new(10.0, 8.0))
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("간단 설명 ({})", lang_code)).size(12.5).color(TEXT_SECONDARY));
                        ui.add(
                            egui::TextEdit::singleline(&mut tr.description)
                                .margin(Vec2::new(10.0, 8.0))
                                .desired_width(f32::INFINITY),
                        );

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            cols[0].label(RichText::new("버전").size(12.5).color(TEXT_SECONDARY));
                            cols[0].add(egui::TextEdit::singleline(&mut ds.version).margin(Vec2::new(10.0, 6.0)).desired_width(160.0));

                            cols[1].label(RichText::new("배지 · 노출").size(12.5).color(TEXT_SECONDARY));
                            cols[1].horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if toggle_chip_sized(ui, "상단 고정", ds.pinned, 108.0).clicked() {
                                    ds.pinned = !ds.pinned;
                                }
                                if toggle_chip_sized(ui, "추천 데이터셋", ds.featured, 120.0).clicked() {
                                    ds.featured = !ds.featured;
                                }
                            });
                        });
                    });

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.is_busy, primary_button("수정 내용 저장", 40.0).min_size(Vec2::new(170.0, 40.0)))
                            .clicked()
                        {
                            match self.save_datasets_local() {
                                Ok(_) => {
                                    self.dirty_datasets = true;
                                    self.pending_changes += 1;
                                    self.last_success_banner =
                                        "수정 내용이 저장되었습니다. 우측 상단 [포털에 반영]을 눌러 웹에 반영하세요."
                                            .to_string();
                                }
                                Err(e) => self.last_error_banner = e,
                            }
                        }
                        if self.dirty_datasets || self.dirty_categories || self.dirty_notices {
                            let apply_btn = egui::Button::new(
                                RichText::new("포털에 반영하기").color(Color32::WHITE).strong().size(13.5),
                            )
                            .fill(SUCCESS_GREEN)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(150.0, 40.0));
                            if ui.add_enabled(!self.is_busy, apply_btn).clicked() {
                                self.start_sync_pending_to_github();
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add_enabled(!self.is_busy, danger_outline_button("삭제", 40.0)).clicked() {
                                self.datasets.remove(idx);
                                self.selected_dataset = if self.datasets.is_empty() {
                                    None
                                } else {
                                    Some(idx.min(self.datasets.len() - 1))
                                };
                                if self.save_datasets_local().is_ok() {
                                    self.dirty_datasets = true;
                                    self.pending_changes += 1;
                                    self.last_success_banner =
                                        "삭제되었습니다. 우측 상단 [포털에 반영]을 눌러 웹에 반영하세요.".to_string();
                                }
                            }
                        });
                    });
                });
            });
    }

    fn render_manage_programs(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("prog_list_panel")
            .resizable(true)
            .default_width(270.0)
            .frame(
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(14.0),
            )
            .show_inside(ui, |ui| {
                if ui.add(primary_button("+ 새 교육 과정 추가", 34.0).min_size(Vec2::new(ui.available_width(), 34.0))).clicked() {
                    let mut n = self.categories.len() + 1;
                    let mut new_id = format!("program-{}", n);
                    while self.categories.iter().any(|c| c.id == new_id) {
                        n += 1;
                        new_id = format!("program-{}", n);
                    }
                    let mut cat = Category {
                        id: new_id,
                        translations: Default::default(),
                    };
                    cat.ensure_languages();
                    self.categories.push(cat);
                    self.selected_program = Some(self.categories.len() - 1);
                }
                ui.add_space(10.0);
                let mut prog_move: Option<(usize, usize)> = None;
                let total_cats = self.categories.len();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, cat) in self.categories.iter().enumerate() {
                        let selected = self.selected_program == Some(i);
                        let cnt = self.datasets.iter().filter(|d| d.programs.contains(&cat.id)).count();
                        let resp = egui::Frame::none()
                            .fill(if selected { BRAND_BLUE_SOFT } else { CARD_BG })
                            .stroke(Stroke::new(1.0_f32, if selected { BRAND_BLUE_BORDER } else { BORDER_LIGHT }))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{}건", cnt))
                                            .size(11.0)
                                            .strong()
                                            .color(if cnt > 0 { BRAND_BLUE } else { TEXT_SECONDARY }),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .add_enabled(i + 1 < total_cats, egui::Button::new("▼").small())
                                            .clicked()
                                        {
                                            prog_move = Some((i, i + 1));
                                        }
                                        if ui
                                            .add_enabled(i > 0, egui::Button::new("▲").small())
                                            .clicked()
                                        {
                                            prog_move = Some((i, i - 1));
                                        }
                                    });
                                });
                                ui.label(RichText::new(cat.display_name()).strong().size(13.5).color(TEXT_DARK));
                                ui.label(RichText::new(&cat.id).size(11.5).color(TEXT_SECONDARY));
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            self.selected_program = Some(i);
                        }
                        ui.add_space(6.0);
                    }
                });
                if let Some((from, to)) = prog_move {
                    self.categories.swap(from, to);
                    if self.selected_program == Some(from) {
                        self.selected_program = Some(to);
                    } else if self.selected_program == Some(to) {
                        self.selected_program = Some(from);
                    }
                    if self.save_categories_local().is_ok() {
                        self.dirty_categories = true;
                        self.pending_changes += 1;
                        self.last_success_banner =
                            "교육 과정 순서가 변경되었습니다. [포털에 반영]을 누르면 웹에 적용됩니다.".to_string();
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(Margin {
                left: 16.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            }))
            .show_inside(ui, |ui| {
                let Some(idx) = self.selected_program else {
                    ui.label("왼쪽 목록에서 교육 과정을 선택하세요.");
                    return;
                };
                if idx >= self.categories.len() {
                    return;
                }

                white_card(ui, "교육 과정 편집", "ID·다국어 이름·한 줄 설명 수정", |ui| {
                    let old_id = self.categories[idx].id.clone();
                    let mut edited_id = old_id.clone();
                    ui.label(RichText::new("교육 과정 ID (영문 소문자·하이픈)").size(12.5).color(TEXT_SECONDARY));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut edited_id)
                                .margin(Vec2::new(10.0, 8.0))
                                .desired_width(280.0),
                        )
                        .lost_focus()
                    {
                        let clean = analyzer::normalize_slug(&edited_id);
                        let is_dup = self
                            .categories
                            .iter()
                            .enumerate()
                            .any(|(i, c)| i != idx && c.id == clean);
                        if !clean.is_empty() && clean != old_id && !is_dup {
                            self.categories[idx].id = clean.clone();
                            for ds in &mut self.datasets {
                                if ds.category == old_id {
                                    ds.category = clean.clone();
                                }
                                for p in &mut ds.programs {
                                    if p == &old_id {
                                        *p = clean.clone();
                                    }
                                }
                            }
                        }
                    }

                    ui.add_space(10.0);
                    let mut req_prog_tr = false;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("다국어 이름 및 설명").strong().color(TEXT_DARK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(!self.is_busy, outline_blue_button("한국어 → 4개 언어 자동 번역", 28.0))
                                .clicked()
                            {
                                req_prog_tr = true;
                            }
                        });
                    });
                    if req_prog_tr {
                        self.start_gemini_translate(TranslateTarget::Program(idx));
                    }
                    ui.add_space(6.0);
                    let tab_w = ((ui.available_width() - 24.0) / 5.0).max(64.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (i, code) in LANG_CODES.iter().enumerate() {
                            if lang_chip_sized(ui, lang_label(code), self.program_lang_tab == i, tab_w).clicked() {
                                self.program_lang_tab = i;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    let lang_code = LANG_CODES[self.program_lang_tab];
                    let tr = self.categories[idx]
                        .translations
                        .entry(lang_code.to_string())
                        .or_default();
                    ui.label(RichText::new(format!("교육 과정 이름 ({})", lang_code)).size(12.5).color(TEXT_SECONDARY));
                    ui.add(egui::TextEdit::singleline(&mut tr.name).margin(Vec2::new(10.0, 8.0)).desired_width(f32::INFINITY));
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("한 줄 설명 ({})", lang_code)).size(12.5).color(TEXT_SECONDARY));
                    ui.add(egui::TextEdit::singleline(&mut tr.description).margin(Vec2::new(10.0, 8.0)).desired_width(f32::INFINITY));
                });

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!self.is_busy, primary_button("교육 과정 저장", 40.0).min_size(Vec2::new(170.0, 40.0)))
                        .clicked()
                    {
                        match self.save_categories_local() {
                            Ok(_) => {
                                self.dirty_categories = true;
                                self.pending_changes += 1;
                                self.last_success_banner =
                                    "교육 과정이 저장되었습니다. 우측 상단 [포털에 반영하기]를 눌러 웹에 반영하세요."
                                        .to_string();
                            }
                            Err(e) => self.last_error_banner = e,
                        }
                    }
                    if self.dirty_datasets || self.dirty_categories || self.dirty_notices {
                        let apply_btn = egui::Button::new(
                            RichText::new("포털에 반영하기").color(Color32::WHITE).strong().size(13.5),
                        )
                        .fill(SUCCESS_GREEN)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(150.0, 40.0));
                        if ui.add_enabled(!self.is_busy, apply_btn).clicked() {
                            self.start_sync_pending_to_github();
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.categories.len() > 1 && ui.add(danger_outline_button("삭제", 40.0)).clicked() {
                            let removed = self.categories.remove(idx).id;
                            let fallback = self.categories[0].id.clone();
                            for ds in &mut self.datasets {
                                ds.programs.retain(|p| p != &removed);
                                if ds.programs.is_empty() {
                                    ds.programs.push(fallback.clone());
                                }
                                if ds.category == removed {
                                    ds.category = ds.programs[0].clone();
                                }
                            }
                            self.draft.programs.retain(|p| p != &removed);
                            if self.draft.programs.is_empty() {
                                self.draft.programs.push(fallback.clone());
                            }
                            if self.draft.category == removed {
                                self.draft.category = self.draft.programs[0].clone();
                            }
                            self.selected_program = Some(idx.min(self.categories.len() - 1));
                            let _ = self.save_categories_local();
                            let _ = self.save_datasets_local();
                            self.dirty_categories = true;
                            self.dirty_datasets = true;
                            self.pending_changes += 1;
                            self.last_success_banner =
                                "교육 과정이 삭제되었습니다. 우측 상단 [포털에 반영]을 눌러 웹에 반영하세요."
                                    .to_string();
                        }
                    });
                });
            });
    }

    fn render_manage_notices(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("notice_list_panel")
            .resizable(true)
            .default_width(280.0)
            .frame(
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(14.0),
            )
            .show_inside(ui, |ui| {
                if ui
                    .add(primary_button("+ 새 공지 추가", 34.0).min_size(Vec2::new(ui.available_width(), 34.0)))
                    .clicked()
                {
                    let today = Local::now().format("%Y-%m-%d").to_string();
                    let mut n = self.notices.len() + 1;
                    let mut new_id = format!("notice-{}", n);
                    while self.notices.iter().any(|item| item.id == new_id) {
                        n += 1;
                        new_id = format!("notice-{}", n);
                    }
                    let notice = Notice::new_empty(new_id, &today);
                    self.notices.insert(0, notice);
                    self.selected_notice = Some(0);
                }
                ui.add_space(10.0);
                let mut notice_move: Option<(usize, usize)> = None;
                let total_notices = self.notices.len();
                if self.notices.is_empty() {
                    ui.label(
                        RichText::new("등록된 공지사항이 없습니다.\n상단 버튼으로 새 공지를 추가하세요.")
                            .size(12.5)
                            .color(TEXT_SECONDARY),
                    );
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (i, notice) in self.notices.iter().enumerate() {
                            let selected = self.selected_notice == Some(i);
                            let resp = egui::Frame::none()
                                .fill(if selected { BRAND_BLUE_SOFT } else { CARD_BG })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if selected { BRAND_BLUE_BORDER } else { BORDER_LIGHT },
                                ))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(10.0, 8.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (st_txt, st_col) = if notice.active {
                                            ("노출 중", SUCCESS_GREEN)
                                        } else {
                                            ("숨김", TEXT_SECONDARY)
                                        };
                                        ui.label(RichText::new(st_txt).size(11.0).strong().color(st_col));
                                        let lvl_txt = match notice.level.as_str() {
                                            "important" => "· 중요",
                                            "warning" => "· 주의",
                                            _ => "· 안내",
                                        };
                                        ui.label(RichText::new(lvl_txt).size(11.0).color(TEXT_SECONDARY));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui
                                                .add_enabled(i + 1 < total_notices, egui::Button::new("▼").small())
                                                .clicked()
                                            {
                                                notice_move = Some((i, i + 1));
                                            }
                                            if ui
                                                .add_enabled(i > 0, egui::Button::new("▲").small())
                                                .clicked()
                                            {
                                                notice_move = Some((i, i - 1));
                                            }
                                        });
                                    });
                                    ui.label(RichText::new(notice.display_title()).strong().size(13.5).color(TEXT_DARK));
                                    ui.label(RichText::new(&notice.created_at).size(11.5).color(TEXT_SECONDARY));
                                })
                                .response
                                .interact(egui::Sense::click());
                            if resp.clicked() {
                                self.selected_notice = Some(i);
                            }
                            ui.add_space(6.0);
                        }
                    });
                }
                if let Some((from, to)) = notice_move {
                    self.notices.swap(from, to);
                    if self.selected_notice == Some(from) {
                        self.selected_notice = Some(to);
                    } else if self.selected_notice == Some(to) {
                        self.selected_notice = Some(from);
                    }
                    if self.save_notices_local().is_ok() {
                        self.dirty_notices = true;
                        self.pending_changes += 1;
                        self.last_success_banner =
                            "공지사항 순서가 변경되었습니다. 우측 상단 [포털에 반영]을 눌러 웹에 반영하세요."
                                .to_string();
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(Margin {
                left: 16.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            }))
            .show_inside(ui, |ui| {
                let Some(idx) = self.selected_notice else {
                    ui.label(
                        RichText::new("왼쪽에서 공지사항을 선택하거나 [+ 새 공지 추가] 버튼을 누르세요.")
                            .color(TEXT_SECONDARY),
                    );
                    return;
                };
                if idx >= self.notices.len() {
                    return;
                }

                egui::ScrollArea::vertical().show(ui, |ui| {
                    white_card(ui, "공지사항 편집", "노출 설정 · 유형 · 다국어 제목 및 내용", |ui| {
                        ui.columns(3, |cols| {
                            cols[0].label(RichText::new("노출 상태").size(12.5).color(TEXT_SECONDARY));
                            let active = self.notices[idx].active;
                            let w0 = cols[0].available_width() - 8.0;
                            if toggle_chip_sized(&mut cols[0], if active { "포털에 노출 중" } else { "숨김 상태" }, active, w0).clicked() {
                                self.notices[idx].active = !active;
                            }

                            cols[1].label(RichText::new("공지 유형").size(12.5).color(TEXT_SECONDARY));
                            egui::ComboBox::from_id_salt("notice_level_combo")
                                .width(cols[1].available_width() - 8.0)
                                .selected_text(match self.notices[idx].level.as_str() {
                                    "important" => "중요 공지 (블루)",
                                    "warning" => "점검 · 주의 (앰버)",
                                    _ => "일반 안내 (기본)",
                                })
                                .show_ui(&mut cols[1], |ui| {
                                    ui.selectable_value(&mut self.notices[idx].level, "info".to_string(), "일반 안내 (기본)");
                                    ui.selectable_value(&mut self.notices[idx].level, "important".to_string(), "중요 공지 (블루)");
                                    ui.selectable_value(&mut self.notices[idx].level, "warning".to_string(), "점검 · 주의 (앰버)");
                                });

                            cols[2].label(RichText::new("작성일 (YYYY-MM-DD)").size(12.5).color(TEXT_SECONDARY));
                            cols[2].add(
                                egui::TextEdit::singleline(&mut self.notices[idx].created_at)
                                    .margin(Vec2::new(10.0, 6.0))
                                    .desired_width(cols[2].available_width()),
                            );
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(10.0);

                        let mut req_notice_tr = false;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("다국어 공지 제목 및 내용").strong().color(TEXT_DARK));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add_enabled(!self.is_busy, outline_blue_button("한국어 → 4개 언어 자동 번역", 28.0))
                                    .clicked()
                                {
                                    req_notice_tr = true;
                                }
                            });
                        });
                        if req_notice_tr {
                            self.start_gemini_translate(TranslateTarget::Notice(idx));
                        }

                        ui.add_space(6.0);
                        let tab_w = ((ui.available_width() - 24.0) / 5.0).max(64.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (i, code) in LANG_CODES.iter().enumerate() {
                                if lang_chip_sized(ui, lang_label(code), self.notice_lang_tab == i, tab_w).clicked() {
                                    self.notice_lang_tab = i;
                                }
                            }
                        });

                        ui.add_space(10.0);
                        let lang_code = LANG_CODES[self.notice_lang_tab];
                        let tr = self.notices[idx]
                            .translations
                            .entry(lang_code.to_string())
                            .or_default();
                        ui.label(RichText::new(format!("공지 제목 ({})", lang_code)).size(12.5).color(TEXT_SECONDARY));
                        ui.add(
                            egui::TextEdit::singleline(&mut tr.title)
                                .hint_text("예: KASTLE 2.0 실습용 데이터셋이 업데이트되었습니다.")
                                .margin(Vec2::new(10.0, 8.0))
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("공지 내용 ({}) — 비워두면 제목만 한 줄 배너로 표시됩니다", lang_code)).size(12.5).color(TEXT_SECONDARY));
                        ui.add(
                            egui::TextEdit::multiline(&mut tr.content)
                                .hint_text("상세 공지 내용을 입력하세요. (클릭 시 펼쳐집니다)")
                                .desired_rows(5)
                                .margin(Vec2::new(10.0, 8.0))
                                .desired_width(f32::INFINITY),
                        );
                    });

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.is_busy, primary_button("공지 저장", 40.0).min_size(Vec2::new(150.0, 40.0)))
                            .clicked()
                        {
                            match self.save_notices_local() {
                                Ok(_) => {
                                    self.dirty_notices = true;
                                    self.pending_changes += 1;
                                    self.last_success_banner =
                                        "공지사항이 저장되었습니다. 우측 상단 [포털에 반영]을 눌러 웹에 반영하세요."
                                            .to_string();
                                }
                                Err(e) => self.last_error_banner = e,
                            }
                        }
                        if self.dirty_datasets || self.dirty_categories || self.dirty_notices {
                            let apply_btn = egui::Button::new(
                                RichText::new("포털에 반영하기").color(Color32::WHITE).strong().size(13.5),
                            )
                            .fill(SUCCESS_GREEN)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(150.0, 40.0));
                            if ui.add_enabled(!self.is_busy, apply_btn).clicked() {
                                self.start_sync_pending_to_github();
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add_enabled(!self.is_busy, danger_outline_button("삭제", 40.0)).clicked() {
                                self.notices.remove(idx);
                                self.selected_notice = if self.notices.is_empty() {
                                    None
                                } else {
                                    Some(idx.min(self.notices.len() - 1))
                                };
                                if self.save_notices_local().is_ok() {
                                    self.dirty_notices = true;
                                    self.pending_changes += 1;
                                    self.last_success_banner =
                                        "공지사항이 삭제되었습니다. 우측 상단 [포털에 반영]을 눌러 웹에 반영하세요."
                                            .to_string();
                                }
                            }
                        });
                    });
                });
            });
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let max_w = ui.available_width().min(760.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(max_w);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(RichText::new("연결 설정 (Hugging Face + GitHub)").strong().size(22.0).color(TEXT_DARK));
                    ui.label(
                        RichText::new("데이터셋 파일은 Hugging Face에, 웹 포털 목록(JSON)은 GitHub에 저장됩니다. 토큰은 Windows DPAPI로 암호화 저장됩니다.")
                            .color(TEXT_SECONDARY),
                    );
                    ui.add_space(16.0);

                    // Card 1: Hugging Face Datasets Storage
                    white_card(ui, "Hugging Face", "데이터셋 파일 저장소 (단일 파일 최대 50 GB · 분할 불필요)", |ui| {
                        ui.label(RichText::new("Hugging Face Dataset 저장소 (형식: 아이디/저장소명)").size(12.5).color(TEXT_SECONDARY));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.hf_repo)
                                    .hint_text("예: t6300k/kastle-datasets")
                                    .margin(Vec2::new(10.0, 8.0))
                                    .desired_width(360.0),
                            )
                            .changed()
                        {
                            self.save_credentials();
                        }
                        ui.add_space(8.0);

                        ui.label(RichText::new("Hugging Face Write 토큰").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.hf_token)
                                        .password(!self.show_hf_token)
                                        .hint_text("hf_...")
                                        .margin(Vec2::new(10.0, 8.0))
                                        .desired_width(420.0),
                                )
                                .changed()
                            {
                                self.save_credentials();
                            }
                            let eye = if self.show_hf_token { "숨기기" } else { "보기" };
                            if ui.add(secondary_button(eye, 34.0)).clicked() {
                                self.show_hf_token = !self.show_hf_token;
                            }
                        });
                        if self.hf_token_saved_encrypted && !self.hf_token.trim().is_empty() {
                            ui.add_space(4.0);
                            info_chip(
                                ui,
                                &format!("Windows DPAPI 암호화 저장됨 ({}자)", self.hf_token.trim().len()),
                                SUCCESS_GREEN,
                                SUCCESS_BG,
                            );
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("발급 경로: huggingface.co → Settings → Access Tokens → Create new token (Type: Write)")
                                .color(TEXT_SECONDARY)
                                .size(12.0),
                        );
                        ui.add_space(8.0);
                        if ui.add(outline_blue_button("Hugging Face 연결 테스트", 36.0)).clicked() {
                            self.save_credentials();
                            match self.validate_hf_connection() {
                                Err(msg) => self.last_error_banner = msg,
                                Ok(()) => match huggingface::verify_connection(&self.hf_repo, &self.hf_token) {
                                    Ok(ok_msg) => {
                                        self.last_error_banner.clear();
                                        self.last_success_banner = ok_msg;
                                    }
                                    Err(err_msg) => {
                                        self.last_success_banner.clear();
                                        self.last_error_banner = err_msg;
                                    }
                                },
                            }
                        }
                    });

                    ui.add_space(14.0);

                    // Card 2: GitHub Pages Catalog Repo
                    white_card(ui, "GitHub", "웹 포털 카탈로그(JSON) 반영용 저장소", |ui| {
                        ui.columns(2, |cols| {
                            cols[0].label(RichText::new("GitHub Owner").size(12.5).color(TEXT_SECONDARY));
                            if cols[0]
                                .add(
                                    egui::TextEdit::singleline(&mut self.github_owner)
                                        .margin(Vec2::new(10.0, 8.0))
                                        .desired_width(f32::INFINITY),
                                )
                                .changed()
                            {
                                self.save_credentials();
                            }

                            cols[1].label(RichText::new("Repository 이름").size(12.5).color(TEXT_SECONDARY));
                            if cols[1]
                                .add(
                                    egui::TextEdit::singleline(&mut self.github_repo)
                                        .margin(Vec2::new(10.0, 8.0))
                                        .desired_width(f32::INFINITY),
                                )
                                .changed()
                            {
                                self.save_credentials();
                            }
                        });
                        ui.add_space(8.0);

                        ui.label(RichText::new("GitHub PAT (개인 액세스 토큰)").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.github_token)
                                        .password(!self.show_token)
                                        .hint_text("github_pat_...")
                                        .margin(Vec2::new(10.0, 8.0))
                                        .desired_width(420.0),
                                )
                                .changed()
                            {
                                self.save_credentials();
                            }
                            let eye_label = if self.show_token { "숨기기" } else { "보기" };
                            if ui.add(secondary_button(eye_label, 34.0)).clicked() {
                                self.show_token = !self.show_token;
                            }
                        });
                        if self.token_saved_encrypted && !self.github_token.trim().is_empty() {
                            ui.add_space(4.0);
                            info_chip(
                                ui,
                                &format!("Windows DPAPI 암호화 저장됨 ({}자)", self.github_token.trim().len()),
                                SUCCESS_GREEN,
                                SUCCESS_BG,
                            );
                        }
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(outline_blue_button("GitHub 연결 테스트", 36.0)).clicked() {
                                self.save_credentials();
                                match self.validate_github_connection() {
                                    Err(msg) => self.last_error_banner = msg,
                                    Ok(()) => match github::verify_connection(
                                        self.github_owner.trim(),
                                        self.github_repo.trim(),
                                        self.github_token.trim(),
                                    ) {
                                        Ok(ok_msg) => {
                                            self.last_error_banner.clear();
                                            self.last_success_banner = ok_msg;
                                        }
                                        Err(err_msg) => {
                                            self.last_success_banner.clear();
                                            self.last_error_banner = err_msg;
                                        }
                                    },
                                }
                            }
                            if ui.add(secondary_button("GitHub 최신 목록 새로고침", 36.0)).clicked() {
                                self.load_initial_data();
                                self.last_success_banner = "GitHub에서 최신 목록을 다시 불러왔습니다.".to_string();
                            }
                        });
                    });

                    ui.add_space(14.0);

                    // Card 3: Gemini API Key (Optional Auto Translation)
                    white_card(ui, "Gemini AI", "한국어 → 4개 언어 자동 번역용 API 키 (선택)", |ui| {
                        ui.label(RichText::new("Gemini API Key").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.gemini_key)
                                        .password(!self.show_gemini_key)
                                        .hint_text("AIza...")
                                        .margin(Vec2::new(10.0, 8.0))
                                        .desired_width(420.0),
                                )
                                .changed()
                            {
                                self.save_credentials();
                            }
                            let eye = if self.show_gemini_key { "숨기기" } else { "보기" };
                            if ui.add(secondary_button(eye, 34.0)).clicked() {
                                self.show_gemini_key = !self.show_gemini_key;
                            }
                        });
                        if self.gemini_key_saved_encrypted && !self.gemini_key.trim().is_empty() {
                            ui.add_space(4.0);
                            info_chip(
                                ui,
                                &format!("Windows DPAPI 암호화 저장됨 ({}자)", self.gemini_key.trim().len()),
                                SUCCESS_GREEN,
                                SUCCESS_BG,
                            );
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("무료 발급 경로: Google AI Studio (aistudio.google.com) → Get API key → Create API key")
                                .color(TEXT_SECONDARY)
                                .size(12.0),
                        );
                    });

                    ui.add_space(14.0);
                    if ui
                        .add(primary_button("설정 완료 → 새 데이터셋 올리기로 이동", 42.0).min_size(Vec2::new(280.0, 42.0)))
                        .clicked()
                    {
                        self.save_credentials();
                        self.last_error_banner.clear();
                        self.tab = AdminTab::QuickUpload;
                    }
                    ui.add_space(16.0);
                });
            });
        });
    }
}

fn format_eta(secs: u64) -> String {
    if secs == 0 {
        return "곧 완료".to_string();
    }
    let m = secs / 60;
    let s = secs % 60;
    if m > 0 {
        format!("약 {}분 {}초 남음", m, s)
    } else {
        format!("약 {}초 남음", s)
    }
}

fn nav_pill(ui: &mut egui::Ui, current: &mut AdminTab, target: AdminTab, label: &str) {
    let active = *current == target;
    let text = if active {
        RichText::new(label).color(BRAND_BLUE).strong().size(13.5)
    } else {
        RichText::new(label).color(TEXT_SECONDARY).size(13.5)
    };
    let btn = egui::Button::new(text)
        .fill(if active { BRAND_BLUE_SOFT } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(
            1.0_f32,
            if active { BRAND_BLUE_BORDER } else { Color32::TRANSPARENT },
        ))
        .rounding(Rounding::same(8.0))
        .min_size(Vec2::new(0.0, 34.0));
    if ui.add(btn).clicked() {
        *current = target;
    }
}

fn primary_button(label: &str, height: f32) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).color(Color32::WHITE).strong().size(13.5))
        .fill(BRAND_BLUE)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(8.0))
        .min_size(Vec2::new(0.0, height))
}

fn outline_blue_button(label: &str, height: f32) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).color(BRAND_BLUE).strong().size(13.5))
        .fill(CARD_BG)
        .stroke(Stroke::new(1.2_f32, BRAND_BLUE))
        .rounding(Rounding::same(8.0))
        .min_size(Vec2::new(0.0, height))
}

fn secondary_button(label: &str, height: f32) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).color(TEXT_DARK).size(13.0))
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
        .rounding(Rounding::same(8.0))
        .min_size(Vec2::new(0.0, height))
}

fn danger_outline_button(label: &str, height: f32) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).color(DANGER_RED).strong().size(13.0))
        .fill(DANGER_BG)
        .stroke(Stroke::new(1.0_f32, DANGER_BORDER))
        .rounding(Rounding::same(8.0))
        .min_size(Vec2::new(76.0, height))
}

fn toggle_chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    toggle_chip_sized(ui, label, selected, 0.0)
}

fn toggle_chip_sized(ui: &mut egui::Ui, label: &str, selected: bool, min_width: f32) -> egui::Response {
    let text = if selected {
        RichText::new(format!("✓ {}", label)).color(BRAND_BLUE).strong().size(12.5)
    } else {
        RichText::new(label).color(TEXT_DARK).size(12.5)
    };
    let btn = egui::Button::new(text)
        .fill(if selected { BRAND_BLUE_SOFT } else { CARD_BG })
        .stroke(Stroke::new(
            1.0_f32,
            if selected { BRAND_BLUE } else { BORDER_STRONG },
        ))
        .rounding(Rounding::same(8.0))
        .min_size(Vec2::new(min_width, 32.0));
    ui.add(btn)
}

fn lang_chip(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    lang_chip_sized(ui, label, active, 0.0)
}

fn lang_chip_sized(ui: &mut egui::Ui, label: &str, active: bool, min_width: f32) -> egui::Response {
    let text = if active {
        RichText::new(label).color(Color32::WHITE).strong().size(12.5)
    } else {
        RichText::new(label).color(TEXT_DARK).size(12.5)
    };
    let btn = egui::Button::new(text)
        .fill(if active { BRAND_BLUE } else { CARD_BG })
        .stroke(Stroke::new(1.0_f32, if active { BRAND_BLUE } else { BORDER_STRONG }))
        .rounding(Rounding::same(6.0))
        .min_size(Vec2::new(min_width, 32.0));
    ui.add(btn)
}

fn info_chip(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.25)))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(9.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).strong().size(12.0));
        });
}

fn white_card(ui: &mut egui::Ui, badge: &str, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
        .rounding(Rounding::same(12.0))
        .inner_margin(20.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                egui::Frame::none()
                    .fill(BRAND_BLUE_SOFT)
                    .stroke(Stroke::new(1.0_f32, BRAND_BLUE_BORDER))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(8.0, 3.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(badge).color(BRAND_BLUE).strong().size(11.5));
                    });
                ui.label(RichText::new(title).strong().size(15.5).color(TEXT_DARK));
            });
            ui.add_space(12.0);
            add_contents(ui);
        });
}

fn detect_workspace_dir() -> Option<PathBuf> {
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("data").join("datasets.json").exists() {
            return Some(cwd);
        }
        if let Some(parent) = cwd.parent() {
            if parent.join("data").join("datasets.json").exists() {
                return Some(parent.to_path_buf());
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur: Option<&Path> = exe.parent();
        while let Some(dir) = cur {
            if dir.join("data").join("datasets.json").exists() {
                return Some(dir.to_path_buf());
            }
            cur = dir.parent();
        }
    }
    None
}

fn configure_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    // Use integer font sizes to avoid blurry fractional-pixel glyph rasterization
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(20.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));

    let mut visuals = egui::Visuals::light();
    visuals.override_text_color = Some(TEXT_DARK);
    visuals.window_rounding = Rounding::same(10.0);
    visuals.selection.bg_fill = BRAND_BLUE_SOFT;
    visuals.selection.stroke = Stroke::new(1.6_f32, BRAND_CYAN);
    visuals.extreme_bg_color = SUBTLE_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_LIGHT);
    visuals.widgets.inactive.bg_fill = SUBTLE_BG;
    visuals.widgets.inactive.weak_bg_fill = SUBTLE_BG;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.2_f32, BORDER_STRONG);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.4_f32, BRAND_BLUE);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);
    visuals.widgets.active.bg_stroke = Stroke::new(1.8_f32, BRAND_CYAN);
    visuals.widgets.active.rounding = Rounding::same(6.0);
    visuals.widgets.open.bg_stroke = Stroke::new(1.5_f32, BRAND_BLUE);
    visuals.widgets.open.rounding = Rounding::same(6.0);
    style.visuals = visuals;

    ctx.set_style(style);
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // 1. Primary UI font: Malgun Gothic (맑은 고딕)
    // 2. CJK fallbacks for Simplified Chinese, Traditional Chinese, and Japanese glyphs
    let font_chain: &[(&str, &str)] = &[
        ("malgun", r"C:\Windows\Fonts\malgun.ttf"),
        ("cjk_sc", r"C:\Windows\Fonts\msyh.ttc"),
        ("cjk_tc", r"C:\Windows\Fonts\msjh.ttc"),
        ("cjk_jp", r"C:\Windows\Fonts\YuGothM.ttc"),
        ("cjk_jp_alt", r"C:\Windows\Fonts\msgothic.ttc"),
    ];

    let mut insert_idx = 0usize;
    for (name, path) in font_chain {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert((*name).to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(insert_idx, (*name).to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push((*name).to_owned());
            insert_idx += 1;
        }
    }

    ctx.set_fonts(fonts);
}

fn decode_logo_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(KASTLE_LOGO_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in bytes.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Some((rgba, info.width, info.height))
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let (rgba, w, h) = decode_logo_rgba()?;
    let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture("kastle_logo", img, egui::TextureOptions::LINEAR))
}

fn load_window_icon() -> Option<egui::IconData> {
    let (rgba, width, height) = decode_logo_rgba()?;
    Some(egui::IconData { rgba, width, height })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1120.0, 780.0])
        .with_min_inner_size([900.0, 620.0])
        .with_title("KASTLE Dataset Admin");
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        multisampling: 4,
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "KASTLE Dataset Admin",
        options,
        Box::new(|cc| Ok(Box::new(KastleAdminApp::new(cc)))),
    )
}
