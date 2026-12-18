#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analyzer;
mod github;
mod models;

use chrono::Local;
use eframe::egui;
use models::{lang_label, Category, Dataset, FileEntry, SiteConfig, SplitArchive, LANG_CODES};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(PartialEq, Eq, Clone, Copy)]
enum AdminTab {
    Datasets,
    Programs,
}

enum WorkerEvent {
    Log(String),
    PublishDone {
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
    auto_commit_after_upload: bool,

    tab: AdminTab,
    categories: Vec<Category>,
    datasets: Vec<Dataset>,
    selected_dataset: Option<usize>,
    selected_program: Option<usize>,
    active_lang: usize,
    search_query: String,

    selected_local_file: Option<PathBuf>,
    file_analysis_note: String,

    is_busy: bool,
    worker_rx: Option<Receiver<WorkerEvent>>,
    logs: Vec<String>,
    status_message: String,
}

impl KastleAdminApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::light());

        let workspace_dir = detect_workspace_dir();
        let mut app = Self {
            workspace_dir,
            github_owner: String::new(),
            github_repo: String::new(),
            github_token: std::env::var("GITHUB_TOKEN").unwrap_or_default(),
            auto_commit_after_upload: true,
            tab: AdminTab::Datasets,
            categories: Vec::new(),
            datasets: Vec::new(),
            selected_dataset: None,
            selected_program: None,
            active_lang: 0,
            search_query: String::new(),
            selected_local_file: None,
            file_analysis_note: String::new(),
            is_busy: false,
            worker_rx: None,
            logs: Vec::new(),
            status_message: String::new(),
        };
        app.load_workspace_data();
        app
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

        match fs::read_to_string(data_dir.join("categories.json")) {
            Ok(raw) => match serde_json::from_str::<Vec<Category>>(&raw) {
                Ok(mut list) => {
                    for c in &mut list {
                        c.ensure_languages();
                    }
                    self.categories = list;
                    self.selected_program = if self.categories.is_empty() { None } else { Some(0) };
                }
                Err(e) => self.push_log(format!("categories.json 파싱 오류: {}", e)),
            },
            Err(e) => self.push_log(format!("categories.json 읽기 오류: {}", e)),
        }

        match fs::read_to_string(data_dir.join("datasets.json")) {
            Ok(raw) => match serde_json::from_str::<Vec<Dataset>>(&raw) {
                Ok(mut list) => {
                    for d in &mut list {
                        d.ensure_defaults();
                    }
                    self.datasets = list;
                    self.selected_dataset = if self.datasets.is_empty() { None } else { Some(0) };
                    self.status_message = format!(
                        "로드 완료: 교육 과정 {}개, 데이터셋 {}개",
                        self.categories.len(),
                        self.datasets.len()
                    );
                }
                Err(e) => self.push_log(format!("datasets.json 파싱 오류: {}", e)),
            },
            Err(e) => self.push_log(format!("datasets.json 읽기 오류: {}", e)),
        }
    }

    fn save_datasets_local(&mut self) -> Result<String, String> {
        let path = self.workspace_dir.join("data").join("datasets.json");
        let text = serde_json::to_string_pretty(&self.datasets)
            .map_err(|e| format!("JSON 직렬화 실패: {}", e))?
            + "\n";
        fs::write(&path, &text).map_err(|e| format!("파일 저장 실패: {}", e))?;
        self.status_message = "로컬 data/datasets.json 저장 완료".to_string();
        self.push_log(format!("저장됨: {}", path.display()));
        Ok(text)
    }

    fn save_categories_local(&mut self) -> Result<String, String> {
        let path = self.workspace_dir.join("data").join("categories.json");
        let text = serde_json::to_string_pretty(&self.categories)
            .map_err(|e| format!("JSON 직렬화 실패: {}", e))?
            + "\n";
        fs::write(&path, &text).map_err(|e| format!("파일 저장 실패: {}", e))?;
        self.status_message = "로컬 data/categories.json 저장 완료".to_string();
        self.push_log(format!("저장됨: {}", path.display()));
        Ok(text)
    }

    fn push_log(&mut self, msg: String) {
        let ts = Local::now().format("%H:%M:%S");
        self.logs.push(format!("[{}] {}", ts, msg));
        if self.logs.len() > 200 {
            self.logs.remove(0);
        }
    }

    fn pick_and_analyze_file(&mut self) {
        let Some(idx) = self.selected_dataset else {
            return;
        };
        if let Some(path) = rfd::FileDialog::new().pick_file() {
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
                    if ds.id.starts_with("new-dataset-") || ds.id.is_empty() {
                        ds.id = summary.normalized_base.clone();
                        ds.slug = summary.normalized_base.clone();
                        ds.release_tag = format!("{}-v{}", ds.id, ds.version);
                    }
                    self.file_analysis_note = format!(
                        "선택 파일: {} | 크기: {} ({} bytes) | 형식: {} | {} | {}",
                        summary.file_name,
                        summary.file_size_display,
                        summary.file_size_bytes,
                        summary.format.join(", "),
                        summary
                            .row_count
                            .map(|r| format!("CSV {}행", r))
                            .or_else(|| summary.image_count.map(|c| format!("이미지 {}장", c)))
                            .unwrap_or_else(|| "행/이미지 수 자동 감지 없음".to_string()),
                        if summary.needs_split {
                            format!("2 GiB 초과 → 1.9 GB 단위 {}개 조각 자동 분할 예정", summary.estimated_parts)
                        } else {
                            "단일 파일 업로드 대상".to_string()
                        }
                    );
                    self.push_log(format!("메타데이터 자동 추출 완료: {}", summary.file_name));
                    self.selected_local_file = Some(path);
                }
                Err(e) => {
                    self.push_log(format!("파일 분석 오류: {}", e));
                }
            }
        }
    }

    fn start_publish_release(&mut self) {
        if self.is_busy {
            return;
        }
        let Some(idx) = self.selected_dataset else {
            return;
        };
        let Some(local_file) = self.selected_local_file.clone() else {
            self.push_log("먼저 업로드할 로컬 데이터셋 파일을 선택해 주세요.".to_string());
            return;
        };
        if self.github_owner.trim().is_empty()
            || self.github_repo.trim().is_empty()
            || self.github_token.trim().is_empty()
        {
            self.push_log("상단의 GitHub Owner, Repo, PAT(토큰)을 모두 입력해 주세요.".to_string());
            return;
        }

        let ds = self.datasets[idx].clone();
        let owner = self.github_owner.trim().to_string();
        let repo = self.github_repo.trim().to_string();
        let token = self.github_token.trim().to_string();
        let tag = if ds.release_tag.trim().is_empty() {
            format!("{}-v{}", ds.id, ds.version)
        } else {
            ds.release_tag.trim().to_string()
        };
        let title = format!("{} v{}", ds.display_title(), ds.version);
        let base_name = analyzer::normalize_slug(&ds.slug);
        let staging_dir = self
            .workspace_dir
            .join("release-staging")
            .join(&tag);

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_busy = true;
        self.push_log(format!("Release 자동 분할·업로드 시작: {}", tag));

        thread::spawn(move || {
            let pkg = match analyzer::package_for_release(&local_file, &staging_dir, &base_name, |m| {
                let _ = tx.send(WorkerEvent::Log(m));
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

            let _ = tx.send(WorkerEvent::Log(format!(
                "GitHub Release 생성/확인 중: {}/{} ({})",
                owner, repo, tag
            )));
            let release = match github::ensure_release(&client, &owner, &repo, &token, &tag, &title, &body) {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                    return;
                }
            };

            let mut file_entries: Vec<FileEntry> = Vec::new();
            let mut restore_url = String::new();
            let mut sums_url = String::new();

            for (i, asset) in pkg.assets.iter().enumerate() {
                let _ = tx.send(WorkerEvent::Log(format!(
                    "업로드 중 ({}/{}): {} ({})",
                    i + 1,
                    pkg.assets.len(),
                    asset.name,
                    asset.size_display
                )));
                match github::upload_release_asset(
                    &client,
                    &release.upload_url,
                    &token,
                    &asset.path,
                    &asset.name,
                ) {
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
            let _ = tx.send(WorkerEvent::PublishDone {
                dataset_index: idx,
                files: file_entries,
                split_archive,
                release_url: release.html_url,
            });
        });
    }

    fn start_commit_json(&mut self, repo_path: &'static str, json_content: String, msg: String) {
        if self.is_busy {
            return;
        }
        if self.github_owner.trim().is_empty()
            || self.github_repo.trim().is_empty()
            || self.github_token.trim().is_empty()
        {
            self.push_log("GitHub Owner, Repo, PAT(토큰)을 입력해 주세요.".to_string());
            return;
        }
        let owner = self.github_owner.trim().to_string();
        let repo = self.github_repo.trim().to_string();
        let token = self.github_token.trim().to_string();

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_busy = true;
        self.push_log(format!("GitHub main 브랜치 커밋 중: {}", repo_path));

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
                        "{} 커밋 완료 (GitHub Pages 자동 배포 트리거됨)",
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
                WorkerEvent::Log(m) => self.push_log(m),
                WorkerEvent::PublishDone {
                    dataset_index,
                    files,
                    split_archive,
                    release_url,
                } => {
                    if let Some(ds) = self.datasets.get_mut(dataset_index) {
                        ds.files = files;
                        ds.split_archive = split_archive;
                        if ds.release_tag.trim().is_empty() {
                            ds.release_tag = format!("{}-v{}", ds.id, ds.version);
                        }
                    }
                    self.push_log(format!("Release 업로드 완료: {}", release_url));
                    match self.save_datasets_local() {
                        Ok(json_text) => {
                            if self.auto_commit_after_upload {
                                let tag = self
                                    .datasets
                                    .get(dataset_index)
                                    .map(|d| d.release_tag.clone())
                                    .unwrap_or_default();
                                pending_commit = Some((
                                    json_text,
                                    format!("Update datasets.json for release {}", tag),
                                ));
                            }
                        }
                        Err(e) => self.push_log(e),
                    }
                    finished = true;
                }
                WorkerEvent::CommitDone(msg) => {
                    self.status_message = msg.clone();
                    self.push_log(msg);
                    finished = true;
                }
                WorkerEvent::Error(err) => {
                    self.status_message = format!("오류: {}", err);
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

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading("KASTLE Dataset Admin");
                ui.separator();
                ui.label("Owner:");
                ui.add(egui::TextEdit::singleline(&mut self.github_owner).desired_width(110.0));
                ui.label("Repo:");
                ui.add(egui::TextEdit::singleline(&mut self.github_repo).desired_width(130.0));
                ui.label("PAT:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.github_token)
                        .password(true)
                        .desired_width(150.0),
                );
                if ui.button("폴더 변경").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.workspace_dir = dir;
                        self.load_workspace_data();
                    }
                }
                if ui.button("새로고침").clicked() {
                    self.load_workspace_data();
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, AdminTab::Datasets, "데이터셋 관리 (datasets.json)");
                ui.selectable_value(&mut self.tab, AdminTab::Programs, "교육 과정 관리 (categories.json)");
                ui.separator();
                ui.label(&self.status_message);
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("log_panel")
            .resizable(true)
            .default_height(110.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("작업 로그");
                    if self.is_busy {
                        ui.spinner();
                        ui.label("처리 중...");
                    }
                });
                egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                    for line in &self.logs {
                        ui.label(egui::RichText::new(line).monospace().size(12.0));
                    }
                });
            });

        egui::SidePanel::left("left_list")
            .default_width(270.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                match self.tab {
                    AdminTab::Datasets => {
                        ui.horizontal(|ui| {
                            ui.strong(format!("데이터셋 ({})", self.datasets.len()));
                            if ui.button("+ 새 데이터셋").clicked() {
                                let default_prog = self
                                    .categories
                                    .first()
                                    .map(|c| c.id.as_str())
                                    .unwrap_or("tabular-ml");
                                let today = Local::now().format("%Y-%m-%d").to_string();
                                let new_ds = Dataset::new_empty(self.datasets.len() + 1, default_prog, &today);
                                self.datasets.insert(0, new_ds);
                                self.selected_dataset = Some(0);
                                self.selected_local_file = None;
                                self.file_analysis_note.clear();
                            }
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .hint_text("ID 또는 이름 검색...")
                                .desired_width(f32::INFINITY),
                        );
                        ui.separator();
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
                                let badge = if ds.status == "published" { "[공개]" } else { "[초안]" };
                                let label = format!("{} {}\n{} · v{}", badge, title, ds.id, ds.version);
                                if ui.selectable_label(selected, label).clicked() {
                                    self.selected_dataset = Some(i);
                                    self.selected_local_file = None;
                                    self.file_analysis_note.clear();
                                }
                            }
                        });
                    }
                    AdminTab::Programs => {
                        ui.horizontal(|ui| {
                            ui.strong(format!("교육 과정 ({})", self.categories.len()));
                            if ui.button("+ 새 과정").clicked() {
                                let mut cat = Category {
                                    id: format!("new-program-{}", self.categories.len() + 1),
                                    translations: Default::default(),
                                };
                                cat.ensure_languages();
                                self.categories.push(cat);
                                self.selected_program = Some(self.categories.len() - 1);
                            }
                        });
                        ui.separator();
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for (i, cat) in self.categories.iter().enumerate() {
                                let selected = self.selected_program == Some(i);
                                let label = format!("{}\n{}", cat.display_name(), cat.id);
                                if ui.selectable_label(selected, label).clicked() {
                                    self.selected_program = Some(i);
                                }
                            }
                        });
                    }
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                AdminTab::Datasets => self.render_dataset_editor(ui),
                AdminTab::Programs => self.render_program_editor(ui),
            });
        });
    }
}

impl KastleAdminApp {
    fn render_dataset_editor(&mut self, ui: &mut egui::Ui) {
        let Some(idx) = self.selected_dataset else {
            ui.label("왼쪽 목록에서 데이터셋을 선택하거나 새로 추가하세요.");
            return;
        };
        if idx >= self.datasets.len() {
            return;
        }

        // 1. File Upload & Auto Metadata Extraction
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong("1. 데이터셋 파일 업로드 & 메타데이터 자동 추출");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.is_busy, egui::Button::new("파일 선택 및 자동 분석..."))
                    .clicked()
                {
                    self.pick_and_analyze_file();
                }
                ui.checkbox(&mut self.auto_commit_after_upload, "업로드 후 GitHub main 자동 커밋");
                if ui
                    .add_enabled(
                        !self.is_busy && self.selected_local_file.is_some(),
                        egui::Button::new("GitHub Releases 자동 분할 업로드 + 게시"),
                    )
                    .clicked()
                {
                    self.start_publish_release();
                }
            });
            if !self.file_analysis_note.is_empty() {
                ui.label(egui::RichText::new(&self.file_analysis_note).color(egui::Color32::from_rgb(37, 99, 235)));
            }
        });

        ui.add_space(10.0);

        // 2. Multilingual Name & Short Description (Matches User's Screenshot)
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong("2. 다국어 이름 및 간단 설명");
            ui.horizontal(|ui| {
                for (i, code) in LANG_CODES.iter().enumerate() {
                    if ui.selectable_label(self.active_lang == i, lang_label(code)).clicked() {
                        self.active_lang = i;
                    }
                }
            });
            ui.add_space(4.0);
            let lang_code = LANG_CODES[self.active_lang];
            let ds = &mut self.datasets[idx];
            let tr = ds.translations.entry(lang_code.to_string()).or_default();
            ui.label(format!("데이터셋 이름 ({})", lang_code));
            ui.add(egui::TextEdit::singleline(&mut tr.title).desired_width(f32::INFINITY));
            ui.add_space(4.0);
            ui.label(format!("간단 설명 ({})", lang_code));
            ui.add(egui::TextEdit::singleline(&mut tr.description).desired_width(f32::INFINITY));
        });

        ui.add_space(10.0);

        // 3. Training Programs Multi-select
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong("3. 소속 교육 과정 (programs — 다중 선택)");
            let ds = &mut self.datasets[idx];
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
        });

        ui.add_space(10.0);

        // 4. Core Metadata
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong("4. 기본 메타데이터");
            let ds = &mut self.datasets[idx];
            egui::Grid::new("meta_grid").num_columns(4).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("데이터셋 ID:");
                if ui.text_edit_singleline(&mut ds.id).changed() {
                    ds.slug = ds.id.clone();
                }
                ui.label("버전:");
                ui.text_edit_singleline(&mut ds.version);
                ui.end_row();

                ui.label("공개 상태:");
                egui::ComboBox::from_id_salt("status_combo")
                    .selected_text(&ds.status)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut ds.status, "published".to_string(), "published (공개)");
                        ui.selectable_value(&mut ds.status, "draft".to_string(), "draft (비공개)");
                    });
                ui.label("수정일:");
                ui.text_edit_singleline(&mut ds.updated_at);
                ui.end_row();

                ui.label("표시 용량:");
                ui.text_edit_singleline(&mut ds.file_size);
                ui.label("Release 태그:");
                ui.text_edit_singleline(&mut ds.release_tag);
                ui.end_row();

                ui.label("라이선스:");
                ui.text_edit_singleline(&mut ds.license);
                ui.label("출처:");
                ui.text_edit_singleline(&mut ds.source);
                ui.end_row();

                ui.label("추천(Featured):");
                ui.checkbox(&mut ds.featured, "추천 배지 표시");
                ui.label("행/이미지 수:");
                let count_info = match (ds.row_count, ds.image_count) {
                    (Some(r), _) => format!("행 {}건", r),
                    (_, Some(c)) => format!("이미지 {}장", c),
                    _ => "미측정".to_string(),
                };
                ui.label(count_info);
                ui.end_row();
            });

            if !ds.files.is_empty() {
                ui.separator();
                ui.strong(format!("등록된 릴리스 파일 ({}개)", ds.files.len()));
                for f in &ds.files {
                    ui.label(format!(
                        "- {} ({}) | URL: {}",
                        f.name,
                        f.size,
                        if f.url.is_empty() { "(미등록)" } else { &f.url }
                    ));
                }
            }
        });

        ui.add_space(10.0);

        // 5. Save / Commit / Delete Actions
        ui.horizontal(|ui| {
            if ui.button("로컬 data/datasets.json 저장").clicked() {
                let _ = self.save_datasets_local();
            }
            if ui
                .add_enabled(!self.is_busy, egui::Button::new("GitHub main에 datasets.json 커밋"))
                .clicked()
            {
                if let Ok(json_text) = self.save_datasets_local() {
                    self.start_commit_json(
                        "data/datasets.json",
                        json_text,
                        "Update data/datasets.json via KASTLE Admin".to_string(),
                    );
                }
            }
            if ui.button("이 데이터셋 삭제").clicked() {
                self.datasets.remove(idx);
                self.selected_dataset = if self.datasets.is_empty() {
                    None
                } else {
                    Some(idx.min(self.datasets.len() - 1))
                };
            }
        });
    }

    fn render_program_editor(&mut self, ui: &mut egui::Ui) {
        let Some(idx) = self.selected_program else {
            ui.label("왼쪽 목록에서 교육 과정을 선택하거나 새로 추가하세요.");
            return;
        };
        if idx >= self.categories.len() {
            return;
        }

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong("교육 과정 정보 편집");
            let old_id = self.categories[idx].id.clone();
            let mut edited_id = old_id.clone();
            ui.horizontal(|ui| {
                ui.label("교육 과정 ID:");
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

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (i, code) in LANG_CODES.iter().enumerate() {
                    if ui.selectable_label(self.active_lang == i, lang_label(code)).clicked() {
                        self.active_lang = i;
                    }
                }
            });
            let lang_code = LANG_CODES[self.active_lang];
            let tr = self.categories[idx]
                .translations
                .entry(lang_code.to_string())
                .or_default();
            ui.label(format!("교육 과정 이름 ({})", lang_code));
            ui.add(egui::TextEdit::singleline(&mut tr.name).desired_width(f32::INFINITY));
            ui.label(format!("한 줄 설명 ({})", lang_code));
            ui.add(egui::TextEdit::singleline(&mut tr.description).desired_width(f32::INFINITY));
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("로컬 data/categories.json 저장").clicked() {
                let _ = self.save_categories_local();
            }
            if ui
                .add_enabled(!self.is_busy, egui::Button::new("GitHub main에 categories.json 커밋"))
                .clicked()
            {
                if let Ok(json_text) = self.save_categories_local() {
                    self.start_commit_json(
                        "data/categories.json",
                        json_text,
                        "Update data/categories.json via KASTLE Admin".to_string(),
                    );
                }
            }
            if self.categories.len() > 1 && ui.button("이 교육 과정 삭제").clicked() {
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
    }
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

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\malgun.ttf",
        r"C:\Windows\Fonts\gulim.ttc",
        r"C:\Windows\Fonts\NotoSansKR-Regular.ttf",
    ];
    for font_path in candidates {
        if let Ok(bytes) = fs::read(font_path) {
            fonts.font_data.insert(
                "korean_ui".to_owned(),
                egui::FontData::from_owned(bytes),
            );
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
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([860.0, 600.0])
            .with_title("KASTLE Global Dataset Admin"),
        ..Default::default()
    };
    eframe::run_native(
        "KASTLE Global Dataset Admin",
        options,
        Box::new(|cc| Ok(Box::new(KastleAdminApp::new(cc)))),
    )
}
