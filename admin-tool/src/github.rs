use base64::Engine;
use reqwest::blocking::{Body, Client};
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use serde::Deserialize;
use serde_json::json;
use std::fs::File;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Deserialize)]
pub struct ExistingAsset {
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseResponse {
    pub upload_url: String,
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<ExistingAsset>,
}

#[derive(Debug, Deserialize)]
pub struct AssetResponse {
    pub browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct ContentGetResponse {
    sha: String,
}

pub fn build_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(3600))
        .build()
        .map_err(|e| format!("HTTP 클라이언트 생성 실패: {}", e))
}

pub fn verify_connection(owner: &str, repo: &str, token: &str) -> Result<String, String> {
    let client = build_client()?;
    let url = format!("https://api.github.com/repos/{}/{}", owner, repo);
    let resp = client
        .get(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .send()
        .map_err(|e| format!("연결 요청 실패: {}", e))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("GitHub 인증 실패 ({}): {}", status, text));
    }
    Ok(format!("GitHub 저장소({}/{}) 인증 성공!", owner, repo))
}

pub fn fetch_raw_file(
    client: &Client,
    owner: &str,
    repo: &str,
    token: &str,
    repo_path: &str,
) -> Result<String, String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/contents/{}?ref=main",
        owner, repo, repo_path
    );
    let mut req = client
        .get(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github.raw+json");
    if !token.trim().is_empty() {
        req = req.header(AUTHORIZATION, format!("Bearer {}", token.trim()));
    }
    let resp = req
        .send()
        .map_err(|e| format!("GitHub 파일 조회 실패 ({}): {}", repo_path, e))?;
    if !resp.status().is_success() {
        let status = resp.status();
        return Err(format!("GitHub 파일 조회 오류 ({} / {})", repo_path, status));
    }
    resp.text()
        .map_err(|e| format!("응답 읽기 실패 ({}): {}", repo_path, e))
}

pub fn ensure_release(
    client: &Client,
    owner: &str,
    repo: &str,
    token: &str,
    tag: &str,
    title: &str,
    body: &str,
) -> Result<ReleaseResponse, String> {
    let get_url = format!(
        "https://api.github.com/repos/{}/{}/releases/tags/{}",
        owner, repo, tag
    );
    let existing = client
        .get(&get_url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .send()
        .map_err(|e| format!("Release 조회 실패: {}", e))?;

    if existing.status().is_success() {
        return existing
            .json::<ReleaseResponse>()
            .map_err(|e| format!("기존 Release 파싱 실패: {}", e));
    }

    let create_url = format!("https://api.github.com/repos/{}/{}/releases", owner, repo);
    let payload = json!({
        "tag_name": tag,
        "name": title,
        "body": body,
        "draft": false,
        "prerelease": false
    });
    let resp = client
        .post(&create_url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .json(&payload)
        .send()
        .map_err(|e| format!("Release 생성 요청 실패: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("Release 생성 오류 ({}): {}", status, text));
    }

    resp.json::<ReleaseResponse>()
        .map_err(|e| format!("Release 응답 파싱 실패: {}", e))
}

pub fn delete_release_asset(
    client: &Client,
    owner: &str,
    repo: &str,
    token: &str,
    asset_id: u64,
) -> Result<(), String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/releases/assets/{}",
        owner, repo, asset_id
    );
    let resp = client
        .delete(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .send()
        .map_err(|e| format!("기존 Asset 삭제 요청 실패: {}", e))?;
    if !resp.status().is_success() && resp.status().as_u16() != 404 {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("기존 Asset 삭제 오류 ({}): {}", status, text));
    }
    Ok(())
}

pub fn upload_release_asset(
    client: &Client,
    upload_url_template: &str,
    token: &str,
    file_path: &Path,
    file_name: &str,
) -> Result<String, String> {
    let base_upload = upload_url_template
        .split('{')
        .next()
        .unwrap_or(upload_url_template);
    let url = format!("{}?name={}", base_upload, file_name);

    let file = File::open(file_path).map_err(|e| format!("업로드 파일 열기 실패: {}", e))?;
    let len = file
        .metadata()
        .map_err(|e| format!("파일 크기 조회 실패: {}", e))?
        .len();

    let resp = client
        .post(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .header(CONTENT_TYPE, "application/octet-stream")
        .header("Content-Length", len.to_string())
        .body(Body::sized(file, len))
        .send()
        .map_err(|e| format!("Asset 업로드 실패 ({}): {}", file_name, e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!(
            "Asset 업로드 오류 ({} / {}): {}",
            file_name, status, text
        ));
    }

    let asset = resp
        .json::<AssetResponse>()
        .map_err(|e| format!("Asset 응답 파싱 실패: {}", e))?;
    Ok(asset.browser_download_url)
}

#[derive(Debug, Clone)]
pub struct DeployRunStatus {
    pub status: String,     // queued | in_progress | completed
    pub conclusion: String, // success | failure | cancelled | ""
}

#[derive(Debug, Deserialize)]
struct WorkflowRunsResponse {
    #[serde(default)]
    workflow_runs: Vec<WorkflowRunItem>,
}

#[derive(Debug, Deserialize)]
struct WorkflowRunItem {
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
}

pub fn fetch_latest_deploy_status(
    client: &Client,
    owner: &str,
    repo: &str,
    token: &str,
) -> Result<DeployRunStatus, String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/actions/workflows/deploy.yml/runs?per_page=1",
        owner, repo
    );
    let mut req = client
        .get(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json");
    if !token.trim().is_empty() {
        req = req.header(AUTHORIZATION, format!("Bearer {}", token.trim()));
    }
    let resp = req
        .send()
        .map_err(|e| format!("배포 상태 조회 실패: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("배포 상태 조회 오류 ({})", resp.status()));
    }
    let parsed: WorkflowRunsResponse = resp
        .json()
        .map_err(|e| format!("배포 상태 파싱 실패: {}", e))?;
    let first = parsed
        .workflow_runs
        .into_iter()
        .next()
        .ok_or_else(|| "배포 이력이 아직 없습니다.".to_string())?;
    Ok(DeployRunStatus {
        status: first.status,
        conclusion: first.conclusion.unwrap_or_default(),
    })
}

pub fn commit_json_file(
    client: &Client,
    owner: &str,
    repo: &str,
    token: &str,
    repo_path: &str,
    content_utf8: &str,
    commit_message: &str,
) -> Result<(), String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/contents/{}",
        owner, repo, repo_path
    );

    let existing_sha = client
        .get(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .send()
        .ok()
        .and_then(|r| {
            if r.status().is_success() {
                r.json::<ContentGetResponse>().ok().map(|c| c.sha)
            } else {
                None
            }
        });

    let encoded = base64::engine::general_purpose::STANDARD.encode(content_utf8.as_bytes());
    let mut payload = json!({
        "message": commit_message,
        "content": encoded,
        "branch": "main"
    });
    if let Some(sha) = existing_sha {
        payload["sha"] = json!(sha);
    }

    let resp = client
        .put(&url)
        .header(USER_AGENT, "KASTLE-Dataset-Admin/0.1")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token))
        .json(&payload)
        .send()
        .map_err(|e| format!("GitHub 커밋 요청 실패: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("GitHub 커밋 오류 ({}): {}", status, text));
    }

    Ok(())
}
