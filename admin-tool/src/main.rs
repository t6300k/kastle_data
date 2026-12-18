#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analyzer;
mod github;
mod models;

use analyzer::FileMetadataSummary;
use chrono::Local;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use models::{lang_label, Category, Dataset, FileEntry, SiteConfig, SplitArchive, LANG_CODES};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

const BRAND_BLUE: Color32 = Color32::from_rgb(37, 99, 235);
const SUCCESS_GREEN: Color32 = Color32::from_rgb(5, 150, 105);
const WARN_AMBER: Color32 = Color32::from_rgb(217, 119, 6);
const MUTED_TEXT: Color32 = Color32::from_rgb(100, 116, 139);
const SURFACE_BG: Color32 = Color32::from_rgb(248, 250, 252);
const BORDER_COLOR: Color32 = Color32::from_rgb(226, 232, 240);

#[derive(PartialEq, Eq, Clone, Copy)]
enum AdminTab {
    QuickUpload,
    ManageDatasets,
    ManagePrograms,
    Settings,
}

enum WorkerEvent {
    Progress(u8, String),
    PublishNewDone {
        dataset: Dataset,
        release_url: String,
    },
    PublishUpdateDone {
        dataset_index: usize,
        files: Vec<FileEntry>,
        split_archive: Option<SplitArchive>,
        release_url: String,
    },
    CommitDone(String),
    Error(String),
}

struct KastleAdminApp {
    workspace_dir: PathBuf,
    github_owner: String,
    github_repo: String,
    github_token: String,

    tab: AdminTab,
    categories: Vec<Category>,
    datasets: Vec<Dataset>,

    // Tab 1: Quick 3-step Upload Draft
    draft: Dataset,
    draft_file: Option<PathBuf>,
    draft_summary: Option<FileMetadataSummary>,
    draft_lang_tab: usize,

    // Tab 2: Manage Existing Datasets
    selected_dataset: Option<usize>,
    manage_file: Option<PathBuf>,
    manage_summary: Option<FileMetadataSummary>,
    manage_lang_tab: usize,
    search_query: String,

    // Tab 3: Manage Programs
    selected_program: Option<usize>,
    program_lang_tab: usize,

    // Worker & Feedback
    is_busy: bool,
    progress_step: u8, // 0=idle, 1=split/hash, 2=upload, 3=commit, 4=done
    progress_text: String,
    last_success_banner: String,
    last_error_banner: String,
    worker_rx: Option<Receiver<WorkerEvent>>,
    logs: Vec<String>,
    show_logs: bool,
}

impl KastleAdminApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts(&cc.egui_ctx);
        configure_style(&cc.egui_ctx);

        let workspace_dir = detect_workspace_dir();
        let today = Local::now().format("%Y-%m-%d").to_string();

        let mut app = Self {
            workspace_dir,
            github_owner: String::new(),
            github_repo: String::new(),
            github_token: std::env::var("GITHUB_TOKEN").unwrap_or_default(),
            tab: AdminTab::QuickUpload,
            categories: Vec::new(),
            datasets: Vec::new(),
            draft: Dataset::new_empty(1, "tabular-ml", &today),
            draft_file: None,
            draft_summary: None,
            draft_lang_tab: 0,
            selected_dataset: None,
            manage_file: None,
            manage_summary: None,
            manage_lang_tab: 0,
            search_query: String::new(),
            selected_program: None,
            program_lang_tab: 0,
            is_busy: false,
            progress_step: 0,
            progress_text: String::new(),
            last_success_banner: String::new(),
            last_error_banner: String::new(),
            worker_rx: None,
            logs: Vec::new(),
            show_logs: false,
        };
        app.load_workspace_data();
        app.reset_draft();
        app
    }

    fn is_github_connected(&self) -> bool {
        !self.github_owner.trim().is_empty()
            && !self.github_repo.trim().is_empty()
            && !self.github_token.trim().is_empty()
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
        self.draft_file = None;
        self.draft_summary = None;
    }

    fn load_workspace_data(&mut self) {
        let data_dir = self.workspace_dir.join("data");
        if let Ok(raw) = fs::read_to_string(data_dir.join("site-config.json")) {
            if let Ok(cfg) = serde_json::from_str::<SiteConfig>(&raw) {
                if !cfg.github_owner.is_empty() && cfg.github_owner != "OWNER_PLACEHOLDER" {
                    self.github_owner = cfg.github_owner;
                }
                if !cfg.github_repository.is_empty() && cfg.github_repository != "REPO_PLACEHOLDER" {
                    self.github_repo = cfg.github_repository;
                }
            }
        }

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
    }

    fn save_datasets_local(&mut self) -> Result<String, String> {
        let path = self.workspace_dir.join("data").join("datasets.json");
        let text = serde_json::to_string_pretty(&self.datasets)
            .map_err(|e| format!("JSON 직렬화 실패: {}", e))?
            + "\n";
        fs::write(&path, &text).map_err(|e| format!("파일 저장 실패: {}", e))?;
        self.push_log(format!("로컬 저장 완료: {}", path.display()));
        Ok(text)
    }

    fn save_categories_local(&mut self) -> Result<String, String> {
        let path = self.workspace_dir.join("data").join("categories.json");
        let text = serde_json::to_string_pretty(&self.categories)
            .map_err(|e| format!("JSON 직렬화 실패: {}", e))?
            + "\n";
        fs::write(&path, &text).map_err(|e| format!("파일 저장 실패: {}", e))?;
        self.push_log(format!("로컬 저장 완료: {}", path.display()));
        Ok(text)
    }

    fn push_log(&mut self, msg: String) {
        let ts = Local::now().format("%H:%M:%S");
        self.logs.push(format!("[{}] {}", ts, msg));
        if self.logs.len() > 200 {
            self.logs.remove(0);
        }
    }

    fn apply_file_to_draft(&mut self, path: PathBuf) {
        match analyzer::analyze_local_file(&path) {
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

                // Suggest default title if empty
                if let Some(en) = self.draft.translations.get_mut("en") {
                    if en.title.trim().is_empty() {
                        en.title = summary.normalized_base.replace('-', " ");
                    }
                }
                self.draft_file = Some(path);
                self.draft_summary = Some(summary.clone());
                self.last_error_banner.clear();
                self.push_log(format!(
                    "파일 자동 분석 완료: {} ({})",
                    summary.file_name, summary.file_size_display
                ));
            }
            Err(e) => {
                self.last_error_banner = format!("파일 분석 실패: {}", e);
                self.push_log(self.last_error_banner.clone());
            }
        }
    }

    fn apply_file_to_selected(&mut self, path: PathBuf) {
        let Some(idx) = self.selected_dataset else {
            return;
        };
        match analyzer::analyze_local_file(&path) {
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
                self.manage_file = Some(path);
                self.manage_summary = Some(summary.clone());
                self.last_error_banner.clear();
                self.push_log(format!(
                    "교체 파일 분석 완료: {} ({})",
                    summary.file_name, summary.file_size_display
                ));
            }
            Err(e) => {
                self.last_error_banner = format!("파일 분석 실패: {}", e);
            }
        }
    }

    fn start_upload_and_publish(&mut self, is_new: bool) {
        if self.is_busy {
            return;
        }
        self.last_error_banner.clear();
        self.last_success_banner.clear();

        if !self.is_github_connected() {
            self.last_error_banner =
                "GitHub 연결 설정이 필요합니다. 상단 'GitHub 연결 설정' 탭에서 PAT 토큰을 입력해 주세요."
                    .to_string();
            self.tab = AdminTab::Settings;
            return;
        }

        let (mut ds, local_file, existing_idx) = if is_new {
            let Some(file) = self.draft_file.clone() else {
                self.last_error_banner = "1단계에서 업로드할 데이터셋 파일을 먼저 선택해 주세요.".to_string();
                return;
            };
            (self.draft.clone(), file, None)
        } else {
            let Some(idx) = self.selected_dataset else {
                return;
            };
            let Some(file) = self.manage_file.clone() else {
                self.last_error_banner = "업로드할 새 데이터셋 파일을 먼저 선택해 주세요.".to_string();
                return;
            };
            (self.datasets[idx].clone(), file, Some(idx))
        };

        // Ensure English title fallback from Korean if English is empty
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
        if ds.programs.is_empty() {
            if let Some(first) = self.categories.first() {
                ds.programs.push(first.id.clone());
                ds.category = first.id.clone();
            }
        } else {
            ds.category = ds.programs[0].clone();
        }
        if ds.release_tag.trim().is_empty() {
            ds.release_tag = format!("{}-v{}", ds.id, ds.version);
        }

        let owner = self.github_owner.trim().to_string();
        let repo = self.github_repo.trim().to_string();
        let token = self.github_token.trim().to_string();
        let tag = ds.release_tag.clone();
        let title = format!("{} v{}", ds.display_title(), ds.version);
        let base_name = analyzer::normalize_slug(&ds.slug);
        let staging_dir = self.workspace_dir.join("release-staging").join(&tag);

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_busy = true;
        self.progress_step = 1;
        self.progress_text = "1/3 단계: 파일 분석, SHA-256 계산 및 분할 준비 중...".to_string();

        thread::spawn(move || {
            let pkg = match analyzer::package_for_release(&local_file, &staging_dir, &base_name, |m| {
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

            let body = format!(
                "KASTLE Global Dataset Portal Release\n\n- Original File: `{}` ({})\n- Original SHA-256: `{}`\n- Split Archive: {}",
                pkg.original_file_name, pkg.original_size_display, pkg.original_sha256, pkg.is_split
            );

            let _ = tx.send(WorkerEvent::Progress(
                2,
                format!("2/3 단계: GitHub Release 준비 중 ({})...", tag),
            ));
            let release = match github::ensure_release(&client, &owner, &repo, &token, &tag, &title, &body) {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            };

            let mut file_entries = Vec::new();
            let mut restore_url = String::new();
            let mut sums_url = String::new();

            for (i, asset) in pkg.assets.iter().enumerate() {
                let _ = tx.send(WorkerEvent::Progress(
                    2,
                    format!(
                        "2/3 단계: GitHub 업로드 중 ({}/{}) — {} ({})",
                        i + 1,
                        pkg.assets.len(),
                        asset.name,
                        asset.size_display
                    ),
                ));
                match github::upload_release_asset(&client, &release.upload_url, &token, &asset.path, &asset.name) {
                    Ok(dl_url) => {
                        if asset.is_part_or_primary {
                            file_entries.push(FileEntry {
                                name: asset.name.clone(),
                                url: dl_url,
                                size: asset.size_display.clone(),
                                sha256: asset.sha256.clone(),
                            });
                        } else if Some(&asset.name) == pkg.restore_script_name.as_ref() {
                            restore_url = dl_url;
                        } else if Some(&asset.name) == pkg.checksum_file_name.as_ref() {
                            sums_url = dl_url;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(WorkerEvent::Error(e));
                        return;
                    }
                }
            }

            let split_archive = if pkg.is_split {
                Some(SplitArchive {
                    method: "binary-split".to_string(),
                    original_file_name: pkg.original_file_name,
                    original_size: pkg.original_size_display,
                    required_disk_space: pkg.required_disk_space,
                    original_sha256: pkg.original_sha256,
                    restore_script_name: pkg.restore_script_name.unwrap_or_default(),
                    restore_script_url: restore_url,
                    checksum_file_name: pkg.checksum_file_name.unwrap_or_default(),
                    checksum_file_url: sums_url,
                })
            } else {
                None
            };

            let _ = fs::remove_dir_all(&staging_dir);

            if let Some(idx) = existing_idx {
                let _ = tx.send(WorkerEvent::PublishUpdateDone {
                    dataset_index: idx,
                    files: file_entries,
                    split_archive,
                    release_url: release.html_url,
                });
            } else {
                ds.files = file_entries;
                ds.split_archive = split_archive;
                let _ = tx.send(WorkerEvent::PublishNewDone {
                    dataset: ds,
                    release_url: release.html_url,
                });
            }
        });
    }

    fn start_commit_json(&mut self, repo_path: &'static str, json_content: String, msg: String) {
        if !self.is_github_connected() {
            self.last_success_banner =
                "로컬 파일에 저장되었습니다. (GitHub PAT를 연결하면 포털에도 자동 반영됩니다.)".to_string();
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

    fn poll_worker(&mut self) {
        let mut finished = false;
        let mut pending_commit: Option<(String, String)> = None;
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
                WorkerEvent::PublishNewDone { dataset, release_url } => {
                    let tag = dataset.release_tag.clone();
                    if let Some(pos) = self.datasets.iter().position(|d| d.id == dataset.id) {
                        self.datasets[pos] = dataset;
                    } else {
                        self.datasets.insert(0, dataset);
                    }
                    self.push_log(format!("Release 업로드 완료: {}", release_url));
                    self.reset_draft();
                    match self.save_datasets_local() {
                        Ok(json_text) => {
                            pending_commit = Some((json_text, format!("Publish dataset release {}", tag)));
                        }
                        Err(e) => self.last_error_banner = e,
                    }
                    finished = true;
                }
                WorkerEvent::PublishUpdateDone {
                    dataset_index,
                    files,
                    split_archive,
                    release_url,
                } => {
                    let mut tag = String::new();
                    if let Some(ds) = self.datasets.get_mut(dataset_index) {
                        ds.files = files;
                        ds.split_archive = split_archive;
                        tag = ds.release_tag.clone();
                    }
                    self.manage_file = None;
                    self.manage_summary = None;
                    self.push_log(format!("Release 업데이트 완료: {}", release_url));
                    match self.save_datasets_local() {
                        Ok(json_text) => {
                            pending_commit = Some((json_text, format!("Update dataset release {}", tag)));
                        }
                        Err(e) => self.last_error_banner = e,
                    }
                    finished = true;
                }
                WorkerEvent::CommitDone(msg) => {
                    self.progress_step = 4;
                    self.progress_text = msg.clone();
                    self.last_success_banner = msg.clone();
                    self.push_log(msg);
                    finished = true;
                }
                WorkerEvent::Error(err) => {
                    self.progress_step = 0;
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
        if let Some((json_text, msg)) = pending_commit {
            self.start_commit_json("data/datasets.json", json_text, msg);
        }
    }
}

impl eframe::App for KastleAdminApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        if self.is_busy {
            ctx.request_repaint();
        }

        // Global drag-and-drop file support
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
                    self.apply_file_to_selected(first_path);
                } else {
                    self.tab = AdminTab::QuickUpload;
                    self.apply_file_to_draft(first_path);
                }
            }
        }

        // Clean Top Navigation Header
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("KASTLE").strong().size(18.0).color(BRAND_BLUE));
                ui.label(RichText::new("Dataset Admin").strong().size(15.0));
                ui.add_space(16.0);

                nav_tab(ui, &mut self.tab, AdminTab::QuickUpload, "1. 새 데이터셋 올리기");
                nav_tab(
                    ui,
                    &mut self.tab,
                    AdminTab::ManageDatasets,
                    &format!("2. 데이터셋 관리 ({})", self.datasets.len()),
                );
                nav_tab(
                    ui,
                    &mut self.tab,
                    AdminTab::ManagePrograms,
                    &format!("3. 교육 과정 관리 ({})", self.categories.len()),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let connected = self.is_github_connected();
                    let badge_text = if connected {
                        format!("● GitHub 연결됨 ({}/{})", self.github_owner, self.github_repo)
                    } else {
                        "● GitHub 연결 설정 필요".to_string()
                    };
                    let badge_color = if connected { SUCCESS_GREEN } else { WARN_AMBER };
                    if ui
                        .button(RichText::new(badge_text).color(badge_color).strong())
                        .clicked()
                    {
                        self.tab = AdminTab::Settings;
                    }
                });
            });
            ui.add_space(8.0);
        });

        // Collapsible Bottom Status & Progress Bar
        egui::TopBottomPanel::bottom("status_footer").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if self.is_busy {
                    ui.spinner();
                    ui.label(RichText::new(&self.progress_text).color(BRAND_BLUE).strong());
                } else if !self.last_error_banner.is_empty() {
                    ui.label(
                        RichText::new(format!("오류: {}", self.last_error_banner))
                            .color(Color32::from_rgb(185, 28, 28))
                            .strong(),
                    );
                } else if !self.last_success_banner.is_empty() {
                    ui.label(RichText::new(&self.last_success_banner).color(SUCCESS_GREEN).strong());
                } else {
                    ui.label(
                        RichText::new("팁: 탐색기에서 데이터셋 파일을 이 창으로 드래그 앤 드롭해도 바로 분석됩니다.")
                            .color(MUTED_TEXT)
                            .size(12.5),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let log_label = if self.show_logs { "로그 접기 ▾" } else { "상세 로그 보기 ▴" };
                    if ui.small_button(log_label).clicked() {
                        self.show_logs = !self.show_logs;
                    }
                });
            });

            if self.show_logs {
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(110.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.label(RichText::new(line).monospace().size(11.5));
                        }
                    });
            }
            ui.add_space(4.0);
        });

        // Main Workspace
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            AdminTab::QuickUpload => self.render_quick_upload(ui),
            AdminTab::ManageDatasets => self.render_manage_datasets(ui),
            AdminTab::ManagePrograms => self.render_manage_programs(ui),
            AdminTab::Settings => self.render_settings(ui),
        });
    }
}

impl KastleAdminApp {
    fn render_quick_upload(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("새 데이터셋 올리기").strong().size(20.0));
            ui.label(
                RichText::new("아래 3단계 순서대로 진행하면 분할 업로드, 메타데이터 등록, 웹 포털 반영이 자동으로 완료됩니다.")
                    .color(MUTED_TEXT),
            );
            ui.add_space(12.0);

            // STEP 1: Pick or Drop File
            step_card(ui, "STEP 1", "데이터셋 파일 선택 (자동 분석)", |ui| {
                ui.horizontal_wrapped(|ui| {
                    let btn = egui::Button::new(
                        RichText::new("  파일 선택하기...  ").color(Color32::WHITE).strong(),
                    )
                    .fill(BRAND_BLUE)
                    .min_size(Vec2::new(150.0, 36.0));
                    if ui.add_enabled(!self.is_busy, btn).clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            self.apply_file_to_draft(path);
                        }
                    }
                    ui.label(
                        RichText::new("또는 파일 탐색기에서 이 창으로 파일을 끌어다 놓으세요.")
                            .color(MUTED_TEXT),
                    );
                });

                if let Some(summary) = &self.draft_summary {
                    ui.add_space(8.0);
                    egui::Frame::none()
                        .fill(Color32::WHITE)
                        .stroke(Stroke::new(1.0, BORDER_COLOR))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(&summary.file_name);
                                ui.separator();
                                ui.label(format!("용량: {}", summary.file_size_display));
                                ui.separator();
                                ui.label(format!("형식: {}", summary.format.join(", ")));
                                if let Some(r) = summary.row_count {
                                    ui.separator();
                                    ui.label(format!("CSV {}행", r));
                                } else if let Some(c) = summary.image_count {
                                    ui.separator();
                                    ui.label(format!("이미지 {}장", c));
                                }
                            });
                            ui.add_space(4.0);
                            if summary.needs_split {
                                ui.label(
                                    RichText::new(format!(
                                        "2 GiB 초과 파일 → 업로드 시 자동으로 1.9 GB 단위 {}개 조각 + Windows 복원 스크립트로 분할됩니다.",
                                        summary.estimated_parts
                                    ))
                                    .color(WARN_AMBER)
                                    .strong(),
                                );
                            } else {
                                ui.label(
                                    RichText::new("단일 파일로 바로 GitHub Releases에 업로드됩니다.")
                                        .color(SUCCESS_GREEN)
                                        .strong(),
                                );
                            }
                        });
                }
            });

            ui.add_space(12.0);

            // STEP 2: Training Programs + Name & One-line Description
            step_card(ui, "STEP 2", "소속 교육 과정 및 이름·간단 설명 입력", |ui| {
                ui.label(RichText::new("이 데이터셋을 사용할 교육 과정을 모두 선택하세요 (다중 선택 가능)").strong());
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for cat in &self.categories {
                        let mut checked = self.draft.programs.contains(&cat.id);
                        if ui.checkbox(&mut checked, cat.display_name()).changed() {
                            if checked {
                                if !self.draft.programs.contains(&cat.id) {
                                    self.draft.programs.push(cat.id.clone());
                                }
                            } else {
                                self.draft.programs.retain(|p| p != &cat.id);
                            }
                            if let Some(first) = self.draft.programs.first() {
                                self.draft.category = first.clone();
                            }
                        }
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("다국어 이름 및 간단 설명").strong());
                    ui.add_space(8.0);
                    for (i, code) in LANG_CODES.iter().enumerate() {
                        if ui.selectable_label(self.draft_lang_tab == i, lang_label(code)).clicked() {
                            self.draft_lang_tab = i;
                        }
                    }
                });
                ui.add_space(4.0);
                let lang_code = LANG_CODES[self.draft_lang_tab];
                let tr = self.draft.translations.entry(lang_code.to_string()).or_default();
                ui.label(format!("데이터셋 이름 ({})", lang_code));
                ui.add(
                    egui::TextEdit::singleline(&mut tr.title)
                        .hint_text("예: 금속 표면 분류 데이터셋")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                ui.label(format!("간단 설명 ({})", lang_code));
                ui.add(
                    egui::TextEdit::singleline(&mut tr.description)
                        .hint_text("예: 산업용 금속 표면 불량 분류 이미지 데이터셋입니다.")
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("공개 설정:");
                    egui::ComboBox::from_id_salt("draft_status")
                        .selected_text(if self.draft.status == "published" {
                            "바로 공개 (published)"
                        } else {
                            "임시 저장 / 비공개 (draft)"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.draft.status, "published".to_string(), "바로 공개 (published)");
                            ui.selectable_value(&mut self.draft.status, "draft".to_string(), "임시 저장 / 비공개 (draft)");
                        });
                    ui.separator();
                    ui.label("버전:");
                    if ui
                        .add(egui::TextEdit::singleline(&mut self.draft.version).desired_width(70.0))
                        .changed()
                    {
                        self.draft.release_tag = format!("{}-v{}", self.draft.id, self.draft.version);
                    }
                    ui.separator();
                    ui.checkbox(&mut self.draft.featured, "추천(Featured) 배지 표시");
                });

                ui.add_space(6.0);
                egui::CollapsingHeader::new("고급 메타데이터 (ID, Release 태그, 라이선스, 출처 — 자동 입력됨)")
                    .default_open(false)
                    .show(ui, |ui| {
                        egui::Grid::new("draft_adv").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label("ID:");
                            if ui.text_edit_singleline(&mut self.draft.id).changed() {
                                self.draft.slug = self.draft.id.clone();
                                self.draft.release_tag = format!("{}-v{}", self.draft.id, self.draft.version);
                            }
                            ui.label("Release 태그:");
                            ui.text_edit_singleline(&mut self.draft.release_tag);
                            ui.end_row();

                            ui.label("라이선스:");
                            ui.text_edit_singleline(&mut self.draft.license);
                            ui.label("출처:");
                            ui.text_edit_singleline(&mut self.draft.source);
                            ui.end_row();
                        });
                    });
            });

            ui.add_space(12.0);

            // STEP 3: One-Click Publish
            step_card(ui, "STEP 3", "GitHub 업로드 및 웹 포털 게시", |ui| {
                ui.horizontal_wrapped(|ui| {
                    let can_publish = !self.is_busy && self.draft_file.is_some();
                    let publish_btn = egui::Button::new(
                        RichText::new("  GitHub에 자동 업로드하고 포털에 게시하기  ")
                            .color(Color32::WHITE)
                            .strong()
                            .size(15.0),
                    )
                    .fill(if can_publish { BRAND_BLUE } else { Color32::from_rgb(148, 163, 184) })
                    .min_size(Vec2::new(320.0, 44.0));

                    if ui.add_enabled(can_publish, publish_btn).clicked() {
                        self.start_upload_and_publish(true);
                    }

                    if ui.add_enabled(!self.is_busy, egui::Button::new("입력 초기화")).clicked() {
                        self.reset_draft();
                    }
                });

                if self.progress_step > 0 {
                    ui.add_space(8.0);
                    let steps = [
                        (1, "1. 파일 분할·해시 계산"),
                        (2, "2. GitHub Releases 업로드"),
                        (3, "3. 포털 카탈로그 반영"),
                    ];
                    ui.horizontal_wrapped(|ui| {
                        for (num, label) in steps {
                            let color = if self.progress_step > num {
                                SUCCESS_GREEN
                            } else if self.progress_step == num {
                                BRAND_BLUE
                            } else {
                                MUTED_TEXT
                            };
                            ui.label(RichText::new(label).color(color).strong());
                            if num < 3 {
                                ui.label(RichText::new("→").color(MUTED_TEXT));
                            }
                        }
                    });
                }
            });

            ui.add_space(16.0);
        });
    }

    fn render_manage_datasets(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("manage_list_panel")
            .resizable(true)
            .default_width(280.0)
            .show_inside(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("데이터셋 검색...")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                let q = self.search_query.trim().to_lowercase();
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
                        let status_tag = if ds.status == "published" { "[공개]" } else { "[비공개]" };
                        let has_url = ds.files.iter().any(|f| !f.url.is_empty());
                        let url_tag = if has_url { "" } else { " (파일 미업로드)" };
                        let text = format!("{} {}{}\n{} · v{}", status_tag, title, url_tag, ds.id, ds.version);
                        if ui.selectable_label(selected, text).clicked() {
                            self.selected_dataset = Some(i);
                            self.manage_file = None;
                            self.manage_summary = None;
                        }
                    }
                });
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(idx) = self.selected_dataset else {
                ui.label("왼쪽 목록에서 수정할 데이터셋을 선택하세요.");
                return;
            };
            if idx >= self.datasets.len() {
                return;
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                // Header + Quick Status Toggle
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(self.datasets[idx].display_title()).strong().size(18.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let is_pub = self.datasets[idx].status == "published";
                        let toggle_text = if is_pub { "현재 공개 중 → 비공개로 숨기기" } else { "현재 비공개 → 공개로 전환" };
                        if ui.button(toggle_text).clicked() {
                            self.datasets[idx].status = if is_pub { "draft" } else { "published" }.to_string();
                        }
                    });
                });
                ui.add_space(8.0);

                // Quick File Upload / Replace for this dataset
                step_card(ui, "파일 업로드", "이 데이터셋에 실제 파일 올리기 / 새 버전 교체", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!self.is_busy, egui::Button::new("로컬 파일 선택...")).clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_file() {
                                self.apply_file_to_selected(path);
                            }
                        }
                        if self.manage_file.is_some() {
                            let up_btn = egui::Button::new(
                                RichText::new("선택한 파일 GitHub Releases에 업로드 + 반영")
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(BRAND_BLUE);
                            if ui.add_enabled(!self.is_busy, up_btn).clicked() {
                                self.start_upload_and_publish(false);
                            }
                        }
                    });
                    if let Some(s) = &self.manage_summary {
                        ui.label(
                            RichText::new(format!(
                                "준비됨: {} ({}) {}",
                                s.file_name,
                                s.file_size_display,
                                if s.needs_split { "— 1.9GB 자동 분할 예정" } else { "— 단일 업로드" }
                            ))
                            .color(BRAND_BLUE),
                        );
                    }
                    let files = &self.datasets[idx].files;
                    if !files.is_empty() {
                        ui.add_space(4.0);
                        for f in files {
                            let status = if f.url.is_empty() { "미업로드" } else { "업로드됨" };
                            ui.label(
                                RichText::new(format!("• {} ({}) — {}", f.name, f.size, status))
                                    .color(if f.url.is_empty() { WARN_AMBER } else { SUCCESS_GREEN })
                                    .size(12.5),
                            );
                        }
                    }
                });

                ui.add_space(10.0);

                // Multilingual Name & Simple Description
                step_card(ui, "정보 수정", "다국어 이름 및 간단 설명 + 소속 교육 과정", |ui| {
                    ui.horizontal(|ui| {
                        for (i, code) in LANG_CODES.iter().enumerate() {
                            if ui.selectable_label(self.manage_lang_tab == i, lang_label(code)).clicked() {
                                self.manage_lang_tab = i;
                            }
                        }
                    });
                    let lang_code = LANG_CODES[self.manage_lang_tab];
                    let ds = &mut self.datasets[idx];
                    let tr = ds.translations.entry(lang_code.to_string()).or_default();
                    ui.label(format!("데이터셋 이름 ({})", lang_code));
                    ui.add(egui::TextEdit::singleline(&mut tr.title).desired_width(f32::INFINITY));
                    ui.label(format!("간단 설명 ({})", lang_code));
                    ui.add(egui::TextEdit::singleline(&mut tr.description).desired_width(f32::INFINITY));

                    ui.add_space(8.0);
                    ui.label(RichText::new("소속 교육 과정 (programs — 다중 선택)").strong());
                    ui.horizontal_wrapped(|ui| {
                        for cat in &self.categories {
                            let mut checked = ds.programs.contains(&cat.id);
                            if ui.checkbox(&mut checked, cat.display_name()).changed() {
                                if checked {
                                    if !ds.programs.contains(&cat.id) {
                                        ds.programs.push(cat.id.clone());
                                    }
                                } else {
                                    ds.programs.retain(|p| p != &cat.id);
                                }
                                if let Some(first) = ds.programs.first() {
                                    ds.category = first.clone();
                                }
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("버전:");
                        ui.add(egui::TextEdit::singleline(&mut ds.version).desired_width(70.0));
                        ui.label("라이선스:");
                        ui.add(egui::TextEdit::singleline(&mut ds.license).desired_width(160.0));
                        ui.label("출처:");
                        ui.add(egui::TextEdit::singleline(&mut ds.source).desired_width(160.0));
                        ui.checkbox(&mut ds.featured, "추천");
                    });
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let save_btn = egui::Button::new(
                        RichText::new("  변경사항 저장 및 포털 반영  ").color(Color32::WHITE).strong(),
                    )
                    .fill(BRAND_BLUE)
                    .min_size(Vec2::new(200.0, 38.0));
                    if ui.add_enabled(!self.is_busy, save_btn).clicked() {
                        if let Ok(json_text) = self.save_datasets_local() {
                            self.start_commit_json(
                                "data/datasets.json",
                                json_text,
                                format!("Update dataset {}", self.datasets[idx].id),
                            );
                        }
                    }
                    if ui.add_enabled(!self.is_busy, egui::Button::new("이 데이터셋 삭제")).clicked() {
                        self.datasets.remove(idx);
                        self.selected_dataset = if self.datasets.is_empty() {
                            None
                        } else {
                            Some(idx.min(self.datasets.len() - 1))
                        };
                    }
                });
            });
        });
    }

    fn render_manage_programs(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("prog_list_panel")
            .resizable(true)
            .default_width(260.0)
            .show_inside(ui, |ui| {
                if ui.button("+ 새 교육 과정 추가").clicked() {
                    let mut cat = Category {
                        id: format!("new-program-{}", self.categories.len() + 1),
                        translations: Default::default(),
                    };
                    cat.ensure_languages();
                    self.categories.push(cat);
                    self.selected_program = Some(self.categories.len() - 1);
                }
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, cat) in self.categories.iter().enumerate() {
                        let selected = self.selected_program == Some(i);
                        let cnt = self
                            .datasets
                            .iter()
                            .filter(|d| d.programs.contains(&cat.id))
                            .count();
                        let label = format!("{} ({}건)\n{}", cat.display_name(), cnt, cat.id);
                        if ui.selectable_label(selected, label).clicked() {
                            self.selected_program = Some(i);
                        }
                    }
                });
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(idx) = self.selected_program else {
                ui.label("왼쪽 목록에서 교육 과정을 선택하세요.");
                return;
            };
            if idx >= self.categories.len() {
                return;
            }

            step_card(ui, "교육 과정 편집", "이름, 설명, ID를 수정하면 데이터셋에도 자동 연동됩니다", |ui| {
                let old_id = self.categories[idx].id.clone();
                let mut edited_id = old_id.clone();
                ui.horizontal(|ui| {
                    ui.label("과정 ID (영문·하이픈):");
                    if ui.text_edit_singleline(&mut edited_id).lost_focus() {
                        let clean = analyzer::normalize_slug(&edited_id);
                        if !clean.is_empty() && clean != old_id {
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
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (i, code) in LANG_CODES.iter().enumerate() {
                        if ui.selectable_label(self.program_lang_tab == i, lang_label(code)).clicked() {
                            self.program_lang_tab = i;
                        }
                    }
                });
                let lang_code = LANG_CODES[self.program_lang_tab];
                let tr = self.categories[idx]
                    .translations
                    .entry(lang_code.to_string())
                    .or_default();
                ui.label(format!("교육 과정 이름 ({})", lang_code));
                ui.add(egui::TextEdit::singleline(&mut tr.name).desired_width(f32::INFINITY));
                ui.label(format!("한 줄 설명 ({})", lang_code));
                ui.add(egui::TextEdit::singleline(&mut tr.description).desired_width(f32::INFINITY));
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let save_btn = egui::Button::new(
                    RichText::new("  교육 과정 저장 및 포털 반영  ").color(Color32::WHITE).strong(),
                )
                .fill(BRAND_BLUE)
                .min_size(Vec2::new(210.0, 38.0));
                if ui.add_enabled(!self.is_busy, save_btn).clicked() {
                    if let Ok(json_text) = self.save_categories_local() {
                        self.start_commit_json(
                            "data/categories.json",
                            json_text,
                            "Update data/categories.json".to_string(),
                        );
                    }
                }
                if self.categories.len() > 1 && ui.button("이 과정 삭제").clicked() {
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
                    self.selected_program = Some(idx.min(self.categories.len() - 1));
                }
            });
        });
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("GitHub 연결 설정").strong().size(20.0));
            ui.label(
                RichText::new("최초 1회만 입력하시면 됩니다. 포털 저장소와 개인 액세스 토큰(PAT)을 설정하세요.")
                    .color(MUTED_TEXT),
            );
            ui.add_space(12.0);

            step_card(ui, "연결 정보", "GitHub 저장소 및 PAT 토큰", |ui| {
                egui::Grid::new("settings_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                    ui.label("GitHub Owner:");
                    ui.add(egui::TextEdit::singleline(&mut self.github_owner).desired_width(280.0));
                    ui.end_row();

                    ui.label("Repository 이름:");
                    ui.add(egui::TextEdit::singleline(&mut self.github_repo).desired_width(280.0));
                    ui.end_row();

                    ui.label("GitHub PAT (토큰):");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.github_token)
                            .password(true)
                            .hint_text("github_pat_...")
                            .desired_width(360.0),
                    );
                    ui.end_row();

                    ui.label("로컬 프로젝트 폴더:");
                    ui.horizontal(|ui| {
                        ui.label(self.workspace_dir.display().to_string());
                        if ui.button("폴더 변경...").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                self.workspace_dir = dir;
                                self.load_workspace_data();
                            }
                        }
                    });
                    ui.end_row();
                });

                ui.add_space(10.0);
                ui.label(
                    RichText::new("PAT 발급 위치: GitHub → Settings → Developer settings → Fine-grained tokens → 저장소 선택 → Contents (Read and write)")
                        .color(MUTED_TEXT)
                        .size(12.5),
                );
                ui.add_space(10.0);
                let ok_btn = egui::Button::new(
                    RichText::new("  설정 완료 → 새 데이터셋 올리기로 이동  ")
                        .color(Color32::WHITE)
                        .strong(),
                )
                .fill(BRAND_BLUE)
                .min_size(Vec2::new(260.0, 38.0));
                if ui.add(ok_btn).clicked() {
                    self.last_error_banner.clear();
                    self.tab = AdminTab::QuickUpload;
                }
            });
        });
    }
}

fn nav_tab(ui: &mut egui::Ui, current: &mut AdminTab, target: AdminTab, label: &str) {
    let active = *current == target;
    let text = if active {
        RichText::new(label).color(Color32::WHITE).strong()
    } else {
        RichText::new(label).color(Color32::from_rgb(30, 41, 59))
    };
    let btn = egui::Button::new(text)
        .fill(if active { BRAND_BLUE } else { SURFACE_BG })
        .stroke(Stroke::new(1.0, if active { BRAND_BLUE } else { BORDER_COLOR }))
        .rounding(Rounding::same(6.0))
        .min_size(Vec2::new(0.0, 32.0));
    if ui.add(btn).clicked() {
        *current = target;
    }
}

fn step_card(ui: &mut egui::Ui, badge: &str, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(SURFACE_BG)
        .stroke(Stroke::new(1.0, BORDER_COLOR))
        .rounding(Rounding::same(10.0))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                egui::Frame::none()
                    .fill(BRAND_BLUE)
                    .rounding(Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(badge).color(Color32::WHITE).strong().size(11.5));
                    });
                ui.label(RichText::new(title).strong().size(15.0));
            });
            ui.add_space(10.0);
            add_contents(ui);
        });
}

fn detect_workspace_dir() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("data").join("datasets.json").exists() {
            return cwd;
        }
        if let Some(parent) = cwd.parent() {
            if parent.join("data").join("datasets.json").exists() {
                return parent.to_path_buf();
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur: Option<&Path> = exe.parent();
        while let Some(dir) = cur {
            if dir.join("data").join("datasets.json").exists() {
                return dir.to_path_buf();
            }
            cur = dir.parent();
        }
    }
    PathBuf::from(".")
}

fn configure_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.window_rounding = Rounding::same(8.0);
    visuals.selection.bg_fill = BRAND_BLUE;
    ctx.set_visuals(visuals);
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\malgun.ttf",
        r"C:\Windows\Fonts\gulim.ttc",
        r"C:\Windows\Fonts\NotoSansKR-Regular.ttf",
    ];
    for font_path in candidates {
        if let Ok(bytes) = fs::read(font_path) {
            fonts
                .font_data
                .insert("korean_ui".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "korean_ui".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("korean_ui".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 760.0])
            .with_min_inner_size([860.0, 620.0])
            .with_title("KASTLE Global Dataset Admin"),
        ..Default::default()
    };
    eframe::run_native(
        "KASTLE Global Dataset Admin",
        options,
        Box::new(|cc| Ok(Box::new(KastleAdminApp::new(cc)))),
    )
}
