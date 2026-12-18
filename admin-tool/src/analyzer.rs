use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

/// 1.9 GB (safely below GitHub Releases' 2 GiB single-file limit)
pub const MAX_CHUNK_BYTES: u64 = 1_900_000_000;

#[derive(Debug, Clone)]
pub struct FileMetadataSummary {
    pub file_name: String,
    pub normalized_base: String,
    pub file_size_bytes: u64,
    pub file_size_display: String,
    pub format: Vec<String>,
    pub row_count: Option<u64>,
    pub image_count: Option<u64>,
    pub needs_split: bool,
    pub estimated_parts: usize,
}

#[derive(Debug, Clone)]
pub struct PreparedAsset {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
    pub size_display: String,
    pub sha256: String,
    pub is_part_or_primary: bool,
}

#[derive(Debug, Clone)]
pub struct PackagingResult {
    pub original_file_name: String,
    pub original_size_display: String,
    pub original_sha256: String,
    pub is_split: bool,
    pub required_disk_space: String,
    pub assets: Vec<PreparedAsset>,
    pub restore_script_name: Option<String>,
    pub checksum_file_name: Option<String>,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1_000.0;
    const MB: f64 = 1_000_000.0;
    const GB: f64 = 1_000_000_000.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn normalize_slug(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "dataset".to_string()
    } else {
        trimmed
    }
}

pub fn analyze_local_file(path: &Path) -> Result<FileMetadataSummary, String> {
    let meta = fs::metadata(path).map_err(|e| format!("파일 정보를 읽을 수 없습니다: {}", e))?;
    let size_bytes = meta.len();
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("dataset.bin")
        .to_string();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dataset");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_uppercase();

    let mut row_count = None;
    let mut image_count = None;

    if ext == "CSV" {
        if let Ok(file) = File::open(path) {
            let reader = BufReader::new(file);
            let lines = reader.lines().count() as u64;
            row_count = Some(lines.saturating_sub(1));
        }
    } else if ext == "ZIP" {
        if let Ok(file) = File::open(path) {
            if let Ok(mut archive) = zip::ZipArchive::new(file) {
                let mut imgs: u64 = 0;
                for i in 0..archive.len() {
                    if let Ok(entry) = archive.by_index_raw(i) {
                        let name = entry.name().to_ascii_lowercase();
                        if name.ends_with(".jpg")
                            || name.ends_with(".jpeg")
                            || name.ends_with(".png")
                            || name.ends_with(".bmp")
                            || name.ends_with(".webp")
                            || name.ends_with(".tif")
                            || name.ends_with(".tiff")
                        {
                            imgs += 1;
                        }
                    }
                }
                if imgs > 0 {
                    image_count = Some(imgs);
                }
            }
        }
    }

    let format = if ext.is_empty() {
        vec!["BIN".to_string()]
    } else {
        vec![ext]
    };

    let needs_split = size_bytes > MAX_CHUNK_BYTES;
    let estimated_parts = if needs_split {
        ((size_bytes + MAX_CHUNK_BYTES - 1) / MAX_CHUNK_BYTES) as usize
    } else {
        1
    };

    Ok(FileMetadataSummary {
        file_name,
        normalized_base: normalize_slug(stem),
        file_size_bytes: size_bytes,
        file_size_display: format_bytes(size_bytes),
        format,
        row_count,
        image_count,
        needs_split,
        estimated_parts,
    })
}

pub fn compute_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("SHA-256 열기 오류: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("SHA-256 읽기 오류: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{:02x}", b)).collect())
}

pub fn package_for_release<F>(
    input_path: &Path,
    staging_dir: &Path,
    base_name: &str,
    mut log: F,
) -> Result<PackagingResult, String>
where
    F: FnMut(String),
{
    let meta = fs::metadata(input_path).map_err(|e| format!("원본 파일 확인 실패: {}", e))?;
    let total_bytes = meta.len();
    let ext = input_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("bin")
        .to_ascii_lowercase();
    let normalized_file_name = format!("{}.{}", base_name, ext);
    let total_display = format_bytes(total_bytes);

    fs::create_dir_all(staging_dir).map_err(|e| format!("임시 폴더 생성 실패: {}", e))?;

    log(format!(
        "원본 SHA-256 계산 중: {} ({})",
        normalized_file_name, total_display
    ));
    let orig_sha = compute_sha256(input_path)?;

    if total_bytes <= MAX_CHUNK_BYTES {
        let dest = staging_dir.join(&normalized_file_name);
        fs::copy(input_path, &dest).map_err(|e| format!("스테이징 복사 실패: {}", e))?;
        return Ok(PackagingResult {
            original_file_name: normalized_file_name.clone(),
            original_size_display: total_display.clone(),
            original_sha256: orig_sha.clone(),
            is_split: false,
            required_disk_space: format!("Approx. {}", format_bytes(total_bytes * 2)),
            assets: vec![PreparedAsset {
                path: dest,
                name: normalized_file_name,
                size_bytes: total_bytes,
                size_display: total_display,
                sha256: orig_sha,
                is_part_or_primary: true,
            }],
            restore_script_name: None,
            checksum_file_name: None,
        });
    }

    log(format!(
        "2 GiB 초과 파일 감지 ({}) → 1.9 GB 단위로 분할 시작...",
        total_display
    ));
    let mut reader = File::open(input_path).map_err(|e| format!("원본 열기 실패: {}", e))?;
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut part_idx: usize = 1;
    let mut assets: Vec<PreparedAsset> = Vec::new();
    let mut sha_lines = vec![format!("{}  {}", orig_sha, normalized_file_name)];
    let mut part_names: Vec<String> = Vec::new();

    loop {
        let part_name = format!("{}.part{:02}", base_name, part_idx);
        let part_path = staging_dir.join(&part_name);
        let mut writer = File::create(&part_path).map_err(|e| format!("조각 생성 실패: {}", e))?;
        let mut part_hasher = Sha256::new();
        let mut written: u64 = 0;

        while written < MAX_CHUNK_BYTES {
            let remain = (MAX_CHUNK_BYTES - written) as usize;
            let to_read = remain.min(buf.len());
            let n = reader
                .read(&mut buf[..to_read])
                .map_err(|e| format!("원본 읽기 실패: {}", e))?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|e| format!("조각 쓰기 실패: {}", e))?;
            part_hasher.update(&buf[..n]);
            written += n as u64;
        }
        writer.flush().ok();

        if written == 0 {
            let _ = fs::remove_file(&part_path);
            break;
        }

        let part_sha: String = part_hasher
            .finalize()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        let part_size_display = format_bytes(written);
        log(format!(
            "분할 조각 생성 완료: {} ({})",
            part_name, part_size_display
        ));
        sha_lines.push(format!("{}  {}", part_sha, part_name));
        part_names.push(part_name.clone());
        assets.push(PreparedAsset {
            path: part_path,
            name: part_name,
            size_bytes: written,
            size_display: part_size_display,
            sha256: part_sha,
            is_part_or_primary: true,
        });
        part_idx += 1;
    }

    // Generate RESTORE-WINDOWS.bat
    let join_expr = part_names.join("+");
    let bat_name = "RESTORE-WINDOWS.bat".to_string();
    let bat_path = staging_dir.join(&bat_name);
    let bat_content = format!(
        "@echo off\r\nsetlocal\r\necho Restoring {orig} from {cnt} binary-split parts...\r\ncopy /b {join} \"{orig}\"\r\nif errorlevel 1 (\r\n  echo [ERROR] Merge failed.\r\n  exit /b 1\r\n)\r\necho Restore complete: {orig}\r\necho Expected SHA-256: {sha}\r\ncertutil -hashfile \"{orig}\" SHA256\r\nendlocal\r\n",
        orig = normalized_file_name,
        cnt = part_names.len(),
        join = join_expr,
        sha = orig_sha
    );
    fs::write(&bat_path, &bat_content).map_err(|e| format!("bat 생성 실패: {}", e))?;
    let bat_sha = compute_sha256(&bat_path)?;
    assets.push(PreparedAsset {
        path: bat_path,
        name: bat_name.clone(),
        size_bytes: bat_content.len() as u64,
        size_display: format_bytes(bat_content.len() as u64),
        sha256: bat_sha,
        is_part_or_primary: false,
    });

    // Generate SHA256SUMS.txt
    let sums_name = "SHA256SUMS.txt".to_string();
    let sums_path = staging_dir.join(&sums_name);
    let sums_content = sha_lines.join("\n") + "\n";
    fs::write(&sums_path, &sums_content).map_err(|e| format!("SHA256SUMS 생성 실패: {}", e))?;
    let sums_sha = compute_sha256(&sums_path)?;
    assets.push(PreparedAsset {
        path: sums_path,
        name: sums_name.clone(),
        size_bytes: sums_content.len() as u64,
        size_display: format_bytes(sums_content.len() as u64),
        sha256: sums_sha,
        is_part_or_primary: false,
    });

    // Generate README.txt
    let readme_name = "README.txt".to_string();
    let readme_path = staging_dir.join(&readme_name);
    let readme_content = format!(
        "KASTLE Global Dataset Portal - Split Archive Guide\nOriginal: {orig} ({size})\nSHA-256: {sha}\n\n[Windows]\ncopy /b {join} \"{orig}\"\n\n[macOS/Linux]\ncat {base}.part* > \"{orig}\"\n",
        orig = normalized_file_name,
        size = total_display,
        sha = orig_sha,
        join = join_expr,
        base = base_name
    );
    fs::write(&readme_path, &readme_content).map_err(|e| format!("README 생성 실패: {}", e))?;
    let readme_sha = compute_sha256(&readme_path)?;
    assets.push(PreparedAsset {
        path: readme_path,
        name: readme_name,
        size_bytes: readme_content.len() as u64,
        size_display: format_bytes(readme_content.len() as u64),
        sha256: readme_sha,
        is_part_or_primary: false,
    });

    Ok(PackagingResult {
        original_file_name: normalized_file_name,
        original_size_display: total_display,
        original_sha256: orig_sha,
        is_split: true,
        required_disk_space: format!(
            "Approx. {} (parts + restored archive + extraction)",
            format_bytes(total_bytes * 2 + 1_000_000_000)
        ),
        assets,
        restore_script_name: Some(bat_name),
        checksum_file_name: Some(sums_name),
    })
}
