use crate::plan::ExtractionPlan;
use crate::Synthesizer;
use serde::{Deserialize, Serialize};
use shale_connectors::RawSheet;
use shale_types::{Result, Schema, ShaleError};

pub struct LlmSynthesizer {
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
}

impl LlmSynthesizer {
    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("SHALE_LLM_KEY").ok()?;
        let endpoint = std::env::var("SHALE_LLM_URL")
            .unwrap_or_else(|_| "https://api.openai.com/v1/chat/completions".into());
        let model = std::env::var("SHALE_LLM_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into());
        Some(Self { endpoint, api_key, model })
    }
}

#[derive(Serialize)]
struct ChatReq<'a> {
    model: &'a str,
    messages: Vec<ChatMsg<'a>>,
    temperature: f32,
}

#[derive(Serialize)]
struct ChatMsg<'a> {
    role: &'a str,
    content: String,
}

#[derive(Deserialize)]
struct ChatResp {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: RespMsg,
}

#[derive(Deserialize)]
struct RespMsg {
    content: String,
}

impl Synthesizer for LlmSynthesizer {
    fn synthesize(&self, sheet: &RawSheet, schema: &Schema) -> Result<ExtractionPlan> {
        let sample = format_sample(sheet, 25);
        let prompt = format!(
            "Return ONLY valid JSON for ExtractionPlan matching schema {:?}.\nSheet sample:\n{}",
            schema.columns, sample
        );
        let body = ChatReq {
            model: &self.model,
            temperature: 0.0,
            messages: vec![ChatMsg { role: "user", content: prompt }],
        };

        let resp: ChatResp = ureq::post(&self.endpoint)
            .header("Authorization", &format!("Bearer {}", self.api_key))
            .send_json(&body)
            .map_err(|e| ShaleError::Synthesis(e.to_string()))?
            .body_mut()
            .read_json()
            .map_err(|e| ShaleError::Synthesis(e.to_string()))?;

        let raw_json = resp
            .choices
            .first()
            .map(|c| strip_fences(&c.message.content))
            .ok_or_else(|| ShaleError::Synthesis("empty llm response".into()))?;

        serde_json::from_str(&raw_json).map_err(|e| ShaleError::Synthesis(e.to_string()))
    }
}

fn format_sample(sheet: &RawSheet, max_rows: usize) -> String {
    sheet
        .rows
        .iter()
        .take(max_rows)
        .enumerate()
        .map(|(r, row)| {
            let cells: Vec<String> = row.iter().enumerate().map(|(c, v)| format!("C{c}:{}", v.as_text())).collect();
            format!("R{r}: [{}]", cells.join(" | "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn strip_fences(s: &str) -> String {
    let trimmed = s.trim();
    trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|x| x.strip_suffix("```"))
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}
