use base64::Engine;
use reqwest::blocking::{Body, Client};
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct TransferProgress {
    pub uploaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_mbps: f64,
    pub eta_secs: u64,
}

type ProgressCallback = Arc<dyn Fn(TransferProgress) + Send + Sync>;

struct ProgressReader<R> {
    inner: R,
    base_offset: u64,
    read_in_chunk: u64,
    total_bytes: u64,
    started_at: Instant,
    last_emit: Instant,
    on_progress: ProgressCallback,
}

impl<R: Read> Read for ProgressReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        if n > 0 {
            self.read_in_chunk += n as u64;
            let uploaded = (self.base_offset + self.read_in_chunk).min(self.total_bytes);
            if self.last_emit.elapsed().as_millis() >= 150 || uploaded >= self.total_bytes {
                let elapsed = self.started_at.elapsed().as_secs_f64().max(0.05);
                let bytes_per_sec = (uploaded as f64) / elapsed;
                let speed_mbps = bytes_per_sec / 1_000_000.0;
                let remaining = self.total_bytes.saturating_sub(uploaded) as f64;
                let eta_secs = if bytes_per_sec > 1.0 {
                    (remaining / bytes_per_sec).ceil() as u64
                } else {
                    0
                };
                (self.on_progress)(TransferProgress {
                    uploaded_bytes: uploaded,
                    total_bytes: self.total_bytes,
                    speed_mbps,
                    eta_secs,
                });
                self.last_emit = Instant::now();
            }
        }
        Ok(n)
    }
}

#[derive(Debug, Deserialize)]
struct PreuploadResponse {
    files: Vec<PreuploadFileInfo>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreuploadFileInfo {
    upload_mode: String,
}

#[derive(Debug, Deserialize)]
struct LfsBatchResponse {
    #[serde(default)]
    transfer: String,
    #[serde(default)]
    objects: Vec<LfsObjectResp>,
}

#[derive(Debug, Deserialize)]
struct LfsObjectResp {
    #[serde(default)]
    actions: Option<LfsActions>,
    #[serde(default)]
    error: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct LfsActions {
    #[serde(default)]
    upload: Option<LfsActionDetail>,
    #[serde(default)]
    verify: Option<LfsActionDetail>,
}

#[derive(Debug, Deserialize)]
struct LfsActionDetail {
    href: String,
    #[serde(default)]
    header: BTreeMap<String, String>,
}

pub fn verify_connection(hf_repo: &str, hf_token: &str) -> Result<String, String> {
    let client = crate::github::build_client()?;
    let url = format!("https://huggingface.co/api/datasets/{}", hf_repo.trim());
    let resp = client
        .get(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(AUTHORIZATION, format!("Bearer {}", hf_token.trim()))
        .send()
        .map_err(|e| format!("Hugging Face 연결 실패: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("Hugging Face 저장소 확인 실패 ({}): {}", status, text));
    }
    Ok(format!("Hugging Face 데이터셋 저장소({}) 연결 성공!", hf_repo.trim()))
}

pub fn upload_dataset_file<F, P>(
    client: &Client,
    hf_repo: &str,
    hf_token: &str,
    local_path: &Path,
    remote_path: &str,
    sha256_hex: &str,
    mut log: F,
    on_progress: P,
) -> Result<String, String>
where
    F: FnMut(String),
    P: Fn(TransferProgress) + Send + Sync + 'static,
{
    let progress_cb: ProgressCallback = Arc::new(on_progress);
    let repo = hf_repo.trim();
    let token = hf_token.trim();
    let file_size = std::fs::metadata(local_path)
        .map_err(|e| format!("파일 크기 조회 실패: {}", e))?
        .len();

    // Read first 512 bytes as sample for preupload
    let mut sample_buf = vec![0u8; file_size.min(512) as usize];
    if !sample_buf.is_empty() {
        let mut f = File::open(local_path).map_err(|e| format!("파일 열기 실패: {}", e))?;
        f.read_exact(&mut sample_buf)
            .map_err(|e| format!("샘플 읽기 실패: {}", e))?;
    }
    let sample_b64 = base64::engine::general_purpose::STANDARD.encode(&sample_buf);

    // 1. Preupload check
    log("Hugging Face 업로드 방식 확인 중 (preupload)...".to_string());
    let preupload_url = format!("https://huggingface.co/api/datasets/{}/preupload/main", repo);
    let preupload_body = json!({
        "files": [{
            "path": remote_path,
            "size": file_size,
            "sample": sample_b64
        }]
    });
    let pre_resp = client
        .post(&preupload_url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .json(&preupload_body)
        .send()
        .map_err(|e| format!("Hugging Face preupload 요청 실패: {}", e))?;

    if !pre_resp.status().is_success() {
        let status = pre_resp.status();
        let text = pre_resp.text().unwrap_or_default();
        return Err(format!("Hugging Face preupload 오류 ({}): {}", status, text));
    }

    let pre_info: PreuploadResponse = pre_resp
        .json()
        .map_err(|e| format!("preupload 응답 파싱 실패: {}", e))?;
    let upload_mode = pre_info
        .files
        .first()
        .map(|f| f.upload_mode.as_str())
        .unwrap_or("lfs");

    // 2. Upload payload (LFS or Regular)
    let commit_line = if upload_mode == "regular" && file_size <= 10 * 1024 * 1024 {
        log("일반 파일 업로드 준비 중...".to_string());
        let raw_bytes = std::fs::read(local_path).map_err(|e| format!("파일 읽기 실패: {}", e))?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&raw_bytes);
        json!({
            "key": "file",
            "value": {
                "path": remote_path,
                "encoding": "base64",
                "content": b64
            }
        })
    } else {
        upload_via_lfs(
            client,
            repo,
            token,
            local_path,
            file_size,
            sha256_hex,
            &mut log,
            &progress_cb,
        )?;
        json!({
            "key": "lfsFile",
            "value": {
                "path": remote_path,
                "algo": "sha256",
                "oid": sha256_hex,
                "size": file_size
            }
        })
    };

    // 3. Commit file to main branch on Hugging Face
    log("Hugging Face 저장소에 파일 커밋 중...".to_string());
    let commit_url = format!("https://huggingface.co/api/datasets/{}/commit/main", repo);
    let header_line = json!({
        "key": "header",
        "value": {
            "summary": format!("Upload {} via KASTLE Dataset Admin", remote_path)
        }
    });
    let ndjson = format!("{}\n{}\n", header_line, commit_line);

    let commit_resp = client
        .post(&commit_url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .header(CONTENT_TYPE, "application/x-ndjson")
        .body(ndjson)
        .send()
        .map_err(|e| format!("Hugging Face 커밋 요청 실패: {}", e))?;

    if !commit_resp.status().is_success() {
        let status = commit_resp.status();
        let text = commit_resp.text().unwrap_or_default();
        return Err(format!("Hugging Face 커밋 오류 ({}): {}", status, text));
    }

    Ok(format!(
        "https://huggingface.co/datasets/{}/resolve/main/{}?download=true",
        repo, remote_path
    ))
}

fn upload_via_lfs<F>(
    client: &Client,
    repo: &str,
    token: &str,
    local_path: &Path,
    file_size: u64,
    sha256_hex: &str,
    log: &mut F,
    on_progress: &ProgressCallback,
) -> Result<(), String>
where
    F: FnMut(String),
{
    let batch_url = format!(
        "https://huggingface.co/datasets/{}.git/info/lfs/objects/batch",
        repo
    );
    let batch_body = json!({
        "operation": "upload",
        "transfers": ["basic", "multipart"],
        "objects": [{
            "oid": sha256_hex,
            "size": file_size
        }],
        "hash_algo": "sha256"
    });

    let resp = client
        .post(&batch_url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .header(ACCEPT, "application/vnd.git-lfs+json")
        .header(CONTENT_TYPE, "application/vnd.git-lfs+json")
        .json(&batch_body)
        .send()
        .map_err(|e| format!("LFS batch 요청 실패: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("LFS batch 오류 ({}): {}", status, text));
    }

    let batch: LfsBatchResponse = resp
        .json()
        .map_err(|e| format!("LFS batch 응답 파싱 실패: {}", e))?;
    let obj = batch
        .objects
        .into_iter()
        .next()
        .ok_or_else(|| "LFS batch 응답에 객체 정보가 없습니다.".to_string())?;

    if let Some(err) = obj.error {
        return Err(format!("LFS 객체 오류: {}", err));
    }

    let Some(actions) = obj.actions else {
        log("동일한 SHA-256 파일이 이미 Hugging Face에 존재하여 업로드를 건너뜁니다.".to_string());
        return Ok(());
    };

    if let Some(upload_action) = actions.upload {
        if batch.transfer == "multipart" {
            let chunk_size: u64 = upload_action
                .header
                .get("chunk_size")
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| "multipart chunk_size 헤더가 없습니다.".to_string())?;

            let mut part_urls: Vec<(usize, String)> = upload_action
                .header
                .iter()
                .filter_map(|(k, v)| k.parse::<usize>().ok().map(|n| (n, v.clone())))
                .collect();
            part_urls.sort_by_key(|(n, _)| *n);

            let mut file = File::open(local_path).map_err(|e| format!("파일 열기 실패: {}", e))?;
            let mut completed_parts = Vec::new();
            let total_parts = part_urls.len();
            let started_at = Instant::now();

            for (part_num, part_url) in part_urls {
                let base_offset = ((part_num - 1) as u64) * chunk_size;
                let remaining = file_size.saturating_sub(base_offset);
                let this_len = remaining.min(chunk_size) as usize;
                let mut chunk = vec![0u8; this_len];
                file.read_exact(&mut chunk)
                    .map_err(|e| format!("파트 {} 읽기 실패: {}", part_num, e))?;

                log(format!(
                    "Hugging Face 대용량 멀티파트 업로드 중 ({}/{})...",
                    part_num, total_parts
                ));
                let progress_reader = ProgressReader {
                    inner: Cursor::new(chunk),
                    base_offset,
                    read_in_chunk: 0,
                    total_bytes: file_size,
                    started_at,
                    last_emit: Instant::now(),
                    on_progress: Arc::clone(on_progress),
                };
                let put_resp = client
                    .put(&part_url)
                    .header(CONTENT_TYPE, "application/octet-stream")
                    .header("Content-Length", this_len.to_string())
                    .body(Body::sized(progress_reader, this_len as u64))
                    .send()
                    .map_err(|e| format!("파트 {} 업로드 실패: {}", part_num, e))?;

                if !put_resp.status().is_success() {
                    let st = put_resp.status();
                    let txt = put_resp.text().unwrap_or_default();
                    return Err(format!("파트 {} 업로드 오류 ({}): {}", part_num, st, txt));
                }

                let etag = put_resp
                    .headers()
                    .get("etag")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_string();

                completed_parts.push(json!({
                    "partNumber": part_num,
                    "etag": etag
                }));
            }

            // Complete multipart upload
            let complete_body = json!({
                "oid": sha256_hex,
                "parts": completed_parts
            });
            let comp_resp = client
                .post(&upload_action.href)
                .header(ACCEPT, "application/vnd.git-lfs+json")
                .header(CONTENT_TYPE, "application/vnd.git-lfs+json")
                .json(&complete_body)
                .send()
                .map_err(|e| format!("멀티파트 완료 요청 실패: {}", e))?;

            if !comp_resp.status().is_success() {
                let st = comp_resp.status();
                let txt = comp_resp.text().unwrap_or_default();
                return Err(format!("멀티파트 완료 오류 ({}): {}", st, txt));
            }
        } else {
            // Basic single-file streaming PUT upload with real-time progress
            log("Hugging Face LFS 스트리밍 업로드 중...".to_string());
            let file = File::open(local_path).map_err(|e| format!("파일 열기 실패: {}", e))?;
            let progress_reader = ProgressReader {
                inner: file,
                base_offset: 0,
                read_in_chunk: 0,
                total_bytes: file_size,
                started_at: Instant::now(),
                last_emit: Instant::now(),
                on_progress: Arc::clone(on_progress),
            };
            let mut req = client
                .put(&upload_action.href)
                .header("Content-Length", file_size.to_string())
                .body(Body::sized(progress_reader, file_size));
            for (k, v) in &upload_action.header {
                req = req.header(k.as_str(), v.as_str());
            }
            let put_resp = req
                .send()
                .map_err(|e| format!("LFS 파일 업로드 실패: {}", e))?;

            if !put_resp.status().is_success() {
                let st = put_resp.status();
                let txt = put_resp.text().unwrap_or_default();
                return Err(format!("LFS 업로드 오류 ({}): {}", st, txt));
            }
        }
    }

    if let Some(verify_action) = actions.verify {
        let verify_body = json!({
            "oid": sha256_hex,
            "size": file_size
        });
        let mut req = client
            .post(&verify_action.href)
            .header(ACCEPT, "application/vnd.git-lfs+json")
            .header(CONTENT_TYPE, "application/vnd.git-lfs+json")
            .json(&verify_body);
        for (k, v) in &verify_action.header {
            req = req.header(k.as_str(), v.as_str());
        }
        let v_resp = req
            .send()
            .map_err(|e| format!("LFS 검증 요청 실패: {}", e))?;
        if !v_resp.status().is_success() {
            let st = v_resp.status();
            let txt = v_resp.text().unwrap_or_default();
            return Err(format!("LFS 검증 오류 ({}): {}", st, txt));
        }
    }

    Ok(())
}
