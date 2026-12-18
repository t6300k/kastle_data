use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
pub struct TranslatedPair {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize)]
struct GeminiResponse {
    #[serde(default)]
    candidates: Vec<GeminiCandidate>,
}

#[derive(Debug, Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiContent>,
}

#[derive(Debug, Deserialize)]
struct GeminiContent {
    #[serde(default)]
    parts: Vec<GeminiPart>,
}

#[derive(Debug, Deserialize)]
struct GeminiPart {
    #[serde(default)]
    text: String,
}

/// Translates Korean title & description into en, zh-cn, zh-tw, ja using Gemini API.
pub fn translate_ko_with_gemini(
    api_key: &str,
    title_ko: &str,
    desc_ko: &str,
    context_kind: &str,
) -> Result<BTreeMap<String, TranslatedPair>, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Gemini API 키가 입력되지 않았습니다. 상단 [연결 설정]에서 입력해 주세요.".to_string());
    }
    if title_ko.trim().is_empty() && desc_ko.trim().is_empty() {
        return Err("먼저 한국어 이름 또는 간단 설명을 입력해 주세요.".to_string());
    }

    let client = crate::github::build_client()?;
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key={}",
        key
    );

    let prompt = format!(
        "You are a professional technical translator for an AI/Machine Learning educational dataset portal (KASTLE).\n\
         Translate the following Korean {kind} title and short description naturally into English (en), Simplified Chinese (zh-cn), Traditional Chinese (zh-tw), and Japanese (ja).\n\
         Keep technical terms concise and accurate. Keep 'KASTLE' unchanged.\n\
         Return ONLY a valid JSON object with exact keys \"en\", \"zh-cn\", \"zh-tw\", \"ja\", each having \"title\" and \"description\" string fields.\n\n\
         Korean title: {title}\n\
         Korean description: {desc}",
        kind = context_kind,
        title = title_ko.trim(),
        desc = desc_ko.trim()
    );

    let body = json!({
        "contents": [{
            "parts": [{ "text": prompt }]
        }],
        "generationConfig": {
            "temperature": 0.2,
            "responseMimeType": "application/json"
        }
    });

    let resp = client
        .post(&url)
        .header(CONTENT_TYPE, "application/json")
        .json(&body)
        .send()
        .map_err(|e| format!("Gemini API 요청 실패: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("Gemini API 오류 ({}): {}", status, text));
    }

    let parsed: GeminiResponse = resp
        .json()
        .map_err(|e| format!("Gemini 응답 파싱 실패: {}", e))?;

    let raw_text = parsed
        .candidates
        .into_iter()
        .next()
        .and_then(|c| c.content)
        .and_then(|c| c.parts.into_iter().next())
        .map(|p| p.text)
        .ok_or_else(|| "Gemini 응답에서 번역 텍스트를 찾을 수 없습니다.".to_string())?;

    let cleaned = raw_text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    serde_json::from_str::<BTreeMap<String, TranslatedPair>>(cleaned)
        .map_err(|e| format!("번역 JSON 해석 실패: {} (응답: {})", e, cleaned))
}
