use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StoredSettings {
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub token_encrypted: String,
    #[serde(default)]
    pub hf_repo: String,
    #[serde(default)]
    pub hf_token_encrypted: String,
    #[serde(default)]
    pub gemini_key_encrypted: String,
    /// Legacy plaintext field (auto-migrated on load)
    #[serde(default, skip_serializing)]
    pub token: String,
}

#[derive(Debug, Clone, Default)]
pub struct LoadedCredentials {
    pub owner: String,
    pub repo: String,
    pub github_token: String,
    pub hf_repo: String,
    pub hf_token: String,
    pub gemini_key: String,
}

pub fn settings_path() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|dir| {
        PathBuf::from(dir)
            .join("kastle-dataset-admin")
            .join("settings.json")
    })
}

#[cfg(windows)]
pub fn encrypt_secret(plain: &str) -> Result<String, String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    if plain.is_empty() {
        return Ok(String::new());
    }

    let mut input = plain.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            ptr::null(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    if ok == 0 {
        return Err("Windows DPAPI 암호화에 실패했습니다.".to_string());
    }

    let encrypted_bytes = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as _);
        vec
    };

    Ok(base64::engine::general_purpose::STANDARD.encode(encrypted_bytes))
}

#[cfg(windows)]
pub fn decrypt_secret(encoded: &str) -> Result<String, String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    if encoded.trim().is_empty() {
        return Ok(String::new());
    }

    let mut raw = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|e| format!("암호화 데이터 디코딩 실패: {}", e))?;

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    if ok == 0 {
        return Err("Windows DPAPI 복호화에 실패했습니다.".to_string());
    }

    let decrypted = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as _);
        vec
    };

    String::from_utf8(decrypted).map_err(|e| format!("토큰 UTF-8 변환 실패: {}", e))
}

#[cfg(not(windows))]
pub fn encrypt_secret(plain: &str) -> Result<String, String> {
    Ok(base64::engine::general_purpose::STANDARD.encode(plain.as_bytes()))
}

#[cfg(not(windows))]
pub fn decrypt_secret(encoded: &str) -> Result<String, String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|e| e.to_string())?;
    String::from_utf8(raw).map_err(|e| e.to_string())
}

pub fn load_credentials() -> Option<LoadedCredentials> {
    let path = settings_path()?;
    let raw = fs::read_to_string(&path).ok()?;
    let stored: StoredSettings = serde_json::from_str(&raw).ok()?;

    let mut github_token = String::new();
    let mut needs_migration = false;

    if !stored.token_encrypted.trim().is_empty() {
        if let Ok(dec) = decrypt_secret(&stored.token_encrypted) {
            github_token = dec;
        }
    } else if !stored.token.trim().is_empty() {
        github_token = stored.token.trim().to_string();
        needs_migration = true;
    }

    let hf_token = if !stored.hf_token_encrypted.trim().is_empty() {
        decrypt_secret(&stored.hf_token_encrypted).unwrap_or_default()
    } else {
        String::new()
    };

    let gemini_key = if !stored.gemini_key_encrypted.trim().is_empty() {
        decrypt_secret(&stored.gemini_key_encrypted).unwrap_or_default()
    } else {
        String::new()
    };

    if needs_migration {
        let _ = save_credentials(
            &stored.owner,
            &stored.repo,
            &github_token,
            &stored.hf_repo,
            &hf_token,
            &gemini_key,
        );
    }

    Some(LoadedCredentials {
        owner: stored.owner.trim().to_string(),
        repo: stored.repo.trim().to_string(),
        github_token,
        hf_repo: stored.hf_repo.trim().to_string(),
        hf_token,
        gemini_key,
    })
}

pub fn save_credentials(
    owner: &str,
    repo: &str,
    github_token: &str,
    hf_repo: &str,
    hf_token: &str,
    gemini_key: &str,
) -> Result<(), String> {
    let path = settings_path().ok_or_else(|| "APPDATA 경로를 찾을 수 없습니다.".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("설정 폴더 생성 실패: {}", e))?;
    }
    let payload = StoredSettings {
        owner: owner.trim().to_string(),
        repo: repo.trim().to_string(),
        token_encrypted: encrypt_secret(github_token.trim())?,
        hf_repo: hf_repo.trim().to_string(),
        hf_token_encrypted: encrypt_secret(hf_token.trim())?,
        gemini_key_encrypted: encrypt_secret(gemini_key.trim())?,
        token: String::new(),
    };
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())? + "\n";
    fs::write(path, text).map_err(|e| format!("설정 파일 저장 실패: {}", e))
}
