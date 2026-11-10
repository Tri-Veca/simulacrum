//! Bark provider abstraction and the authored/mock/sidecar implementations.
//!
//! Providers turn a bounded [`BarkRequest`] into one or more breath-sized
//! bubbles of voice. The sidecar provider shells out to a local llama.cpp
//! `llama-server`; authored and mock providers are the offline fallbacks and
//! test doubles.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use regex::Regex;
use serde::Deserialize;
use ureq::Agent;

use crate::infrastructure::llm::request::{BarkKind, BarkRequest, DepthLevel, SpeakerKind};
use crate::infrastructure::llm::response::BarkResponse;
use crate::infrastructure::llm::{ChatFormat, ModelConfig};

/// Directory (relative to the working directory) holding dialogue content.
pub const DIALOGUE_DATA_DIR: &str = "data/dialogue";

/// Hard cap for a single breath-sized bubble.
pub const BUBBLE_CHAR_CAP: usize = 80;

/// Minimum length for a standalone bubble. Shorter fragments are merged into an
/// adjacent bubble when possible, so complete thoughts are never orphaned.
pub const MIN_BUBBLE_CHARS: usize = 30;

/// Produces one conversational response (one or more bubbles) for a request.
pub trait BarkProvider: Send + Sync {
    fn generate(&self, request: &BarkRequest) -> BarkResponse;

    /// Optional cleanup (for example, killing a spawned sidecar process).
    fn shutdown(&mut self) {}

    /// Human-readable name of this provider, for dev HUD/debugging.
    fn provider_name(&self) -> &'static str {
        "Unknown"
    }
}

/// Author-written bark templates, grouped by kind.
#[derive(Debug, Clone, Default)]
pub struct BarkTemplates {
    pub greeting: Vec<String>,
    pub generic: Vec<String>,
}

impl BarkTemplates {
    /// Loads and validates bark templates from `barks.json`.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, String> {
        let path = dir.as_ref().join("barks.json");
        let contents = std::fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let raw: RawBarks = serde_json::from_str(&contents)
            .map_err(|err| format!("failed to parse {}: {err}", path.display()))?;

        if raw.greeting.is_empty() && raw.generic.is_empty() {
            return Err(format!(
                "{}: at least one greeting or generic line is required",
                path.display()
            ));
        }

        Ok(Self {
            greeting: raw.greeting,
            generic: raw.generic,
        })
    }
}

#[derive(Deserialize)]
struct RawBarks {
    #[serde(default)]
    greeting: Vec<String>,
    #[serde(default)]
    generic: Vec<String>,
}

/// A provider that fills authored templates with bounded facts.
pub struct AuthoredProvider {
    templates: BarkTemplates,
}

impl AuthoredProvider {
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, String> {
        Ok(Self {
            templates: BarkTemplates::load_from_dir(dir)?,
        })
    }
}

impl BarkProvider for AuthoredProvider {
    fn generate(&self, request: &BarkRequest) -> BarkResponse {
        let pool = match request.kind {
            BarkKind::Greeting if !self.templates.greeting.is_empty() => &self.templates.greeting,
            _ if !self.templates.generic.is_empty() => &self.templates.generic,
            _ => &self.templates.greeting,
        };

        if pool.is_empty() {
            return BarkResponse {
                bubbles: Vec::new(),
            };
        }

        let mut rng = StdRng::seed_from_u64(request.seed);
        let template = &pool[rng.gen_range(0..pool.len())];
        BarkResponse {
            bubbles: bubbles_from(&fill(template, request), request),
        }
    }

    fn provider_name(&self) -> &'static str {
        "Authored"
    }
}

/// A deterministic provider for tests and pipeline sanity checks.
pub struct MockProvider;

impl BarkProvider for MockProvider {
    fn generate(&self, request: &BarkRequest) -> BarkResponse {
        BarkResponse {
            bubbles: vec![
                format!("[{:?} #{}]", request.kind, request.speaker_id),
                "That's all I've got for now.".to_string(),
            ],
        }
    }

    fn provider_name(&self) -> &'static str {
        "Mock"
    }
}

/// Spawn/request spec for the llama.cpp sidecar.
struct SpawnSpec {
    program: std::path::PathBuf,
    args: Vec<String>,
}

/// A provider that talks to a local `llama-server` over HTTP.
///
/// On any failure it falls back to authored barks so voice degrades gracefully.
pub struct SidecarProvider {
    address: String,
    spawn: SpawnSpec,
    chat_format: ChatFormat,
    child: Mutex<Option<Child>>,
    agent: Agent,
    fallback: Box<dyn BarkProvider>,
}

impl SidecarProvider {
    /// `config` must point at an existing binary and model.
    pub fn new(config: &ModelConfig, fallback: Box<dyn BarkProvider>) -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() as usize).saturating_sub(1).max(1))
            .unwrap_or(4)
            .min(8);

        let args = vec![
            "-m".to_string(),
            config.model_path.to_string_lossy().into_owned(),
            "--host".to_string(),
            "127.0.0.1".to_string(),
            "--port".to_string(),
            config.port.to_string(),
            "-c".to_string(),
            config.ctx_size.to_string(),
            "-t".to_string(),
            threads.to_string(),
            "-ngl".to_string(),
            config.n_gpu_layers.to_string(),
            "--jinja".to_string(),
        ];

        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_millis(config.timeout_ms))
            .build();

        Self {
            address: format!("http://127.0.0.1:{}", config.port),
            spawn: SpawnSpec {
                program: config.llama_server_path.clone(),
                args,
            },
            chat_format: config.chat_format,
            child: Mutex::new(None),
            agent,
            fallback,
        }
    }

    fn ensure_and_complete(&self, request: &BarkRequest) -> Option<String> {
        if !self.ensure_running() {
            bevy::log::warn!("llm sidecar unavailable; using authored barks");
            return None;
        }

        match self.complete(request) {
            Ok(text) => Some(text),
            Err(err) => {
                bevy::log::error!("llm sidecar request failed: {err}");
                None
            }
        }
    }

    fn ensure_running(&self) -> bool {
        if self.health_ok() {
            return true;
        }

        let mut guard = self.child.lock().unwrap();
        if guard.is_none() {
            match Command::new(&self.spawn.program)
                .args(&self.spawn.args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => *guard = Some(child),
                Err(err) => {
                    bevy::log::error!(
                        "failed to spawn llama-server {}: {err}",
                        self.spawn.program.display()
                    );
                    return false;
                }
            }
        }

        let mut tries = 0;
        while tries < 100 {
            if self.health_ok() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(250));
            tries += 1;
        }
        false
    }

    fn health_ok(&self) -> bool {
        self.agent
            .get(&format!("{}/health", self.address))
            .call()
            .map(|response| response.status() == 200)
            .unwrap_or(false)
    }

    fn complete(&self, request: &BarkRequest) -> Result<String, String> {
        let stops: Vec<&str> = match self.chat_format {
            ChatFormat::Phi => vec!["<|end|>", "\n\n", "User:"],
            ChatFormat::Qwen => vec!["<|im_end|>", "\n\n", "User:"],
        };
        let body = serde_json::json!({
            "messages": [
                { "role": "system", "content": build_system_message() },
                { "role": "user", "content": build_instruction(request) },
            ],
            "max_tokens": request.total_budget_estimate(),
            "temperature": 0.7,
            "top_p": 0.9,
            "min_p": 0.05,
            "stop": stops,
            "seed": request.seed,
        });
        let body = serde_json::to_string(&body).map_err(|err| err.to_string())?;

        let response = self
            .agent
            .post(&format!("{}/v1/chat/completions", self.address))
            .set("Content-Type", "application/json")
            .send_string(&body)
            .map_err(|err| err.to_string())?;

        let text = response.into_string().map_err(|err| err.to_string())?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|err| err.to_string())?;

        json.get("choices")
            .and_then(|choices| choices.get(0))
            .and_then(|choice| choice.get("message"))
            .and_then(|message| message.get("content"))
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("chat response missing content: {text}"))
    }
}

impl BarkProvider for SidecarProvider {
    fn generate(&self, request: &BarkRequest) -> BarkResponse {
        match self.ensure_and_complete(request) {
            Some(text) => BarkResponse {
                bubbles: bubbles_from(&text, request),
            },
            None => self.fallback.generate(request),
        }
    }

    fn shutdown(&mut self) {
        if let Some(mut child) = self.child.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn provider_name(&self) -> &'static str {
        "Sidecar"
    }
}

/// Builds the harness instruction for a request (depth × kind × trigger × tone).
fn build_instruction(request: &BarkRequest) -> String {
    let facts = &request.facts;
    let mut s = String::new();
    s.push_str(&format!(
        "You are {}, a resident of a quiet little town.\n",
        request.speaker_name
    ));
    s.push_str(&format!(
        "Mood: {}. Personal goal: {}.\n",
        facts.mood, facts.goal
    ));

    if request.depth >= DepthLevel::Teaser {
        if let Some(want) = &facts.want {
            s.push_str(&format!("What this character wants: {want}\n"));
        }
    }
    if request.depth >= DepthLevel::Thread {
        if let Some(obstacle) = &facts.obstacle {
            s.push_str(&format!("A personal obstacle: {obstacle}\n"));
        }
        if let Some(secret) = &facts.secret {
            s.push_str(&format!("A secret: {secret}\n"));
        }
    }

    if request.depth >= DepthLevel::Teaser && !facts.links.is_empty() {
        s.push_str(&format!(
            "People in this character's life (may be mentioned by name): {}.\n",
            facts.links.join(", ")
        ));
    }

    match request.kind_of_character {
        SpeakerKind::Caricature => {
            s.push_str("This character is deliberately simple and exaggerated: keep it one-note and lively, never introspective or self-aware.\n");
        }
        SpeakerKind::Player => {
            s.push_str("This character is down-to-earth and grounded.\n");
        }
        SpeakerKind::Nuanced => {
            s.push_str("This character has real interiority.\n");
        }
    }

    let trigger = match request.kind {
        BarkKind::Greeting => "a stranger greets them",
        BarkKind::PlayerMessage => "the player speaks to them",
        BarkKind::TierChanged => "something in their life just changed",
        BarkKind::ThreadOpened => "their story is starting to deepen",
        BarkKind::StoryResolved => "something has finally settled",
    };
    s.push_str(&format!(
        "The player just {trigger}. Respond in character.\n"
    ));
    s.push_str(
        "Speak only in first person, as spoken words. Never describe actions, \
         gestures, or tone.\n",
    );

    // Depth nudges: deeper conversations earn more disclosure (caricatures stay
    // shallow regardless).
    if request.kind_of_character != SpeakerKind::Caricature {
        match request.depth {
            DepthLevel::Seed => {}
            DepthLevel::Teaser => {
                s.push_str("You may hint at something you want.\n");
            }
            DepthLevel::Thread => {
                s.push_str(
                    "If the conversation earns it, share a little about a personal obstacle.\n",
                );
            }
            DepthLevel::Arc => {
                s.push_str(
                    "This conversation has earned real depth: you may open up, admit \
                     a contradiction, or hint at a secret — always fully in character.\n",
                );
            }
        }
    }

    if let Some(message) = &request.player_message {
        s.push_str(&format!(
            "The player says: \"{message}\". Respond to the player directly.\n"
        ));
    }

    if !request.conversation.is_empty() {
        s.push_str("Recent conversation:\n");
        for beat in &request.conversation {
            s.push_str(&format!("- {}: {}\n", beat.speaker, beat.text));
        }
    }

    s.push_str(&format!(
        "Speak ONE beat per line, at most {} lines total, no line over 15 words, \
         nothing longer than a spoken breath. No monologues.\n",
        request.bubbles_cap
    ));
    if !request.tone_register.is_empty() {
        s.push_str(&format!("Tone: {}.\n", request.tone_register));
    }
    s
}

/// Fixed system message: the character's conduct and output rules. Kept in the
/// system role so the model treats them as standing instructions rather than
/// conversation content.
fn build_system_message() -> String {
    "You are the voice of a character who is simply a person living in this \
     world. Never mention the simulation, the game, the AI, a model, being \
     fictional, or any meta concept, and never break character. Always speak as \
     the character in the first person; never narrate the player's actions or \
     the character's own in the third person. Do not add stage directions, \
     labels, or framing. Never write action or tone beats such as \"she sighs\", \
     \"he admits\", \"they mutter\", or \"Name stares\"; output only the words \
     the character says out loud, with no quotation marks around the whole line. \
     Never plan out loud or show internal reasoning. Never resolve \
     contradictions. If a fact is not given, do not invent it: hold the gap with \
     a surface answer or a redirect. Output only the spoken lines. Complete \
     thoughts only. No sentence fragments. Never end a bubble mid-thought. Use \
     em-dashes or ellipses for dramatic pauses. Never use isolated periods \
     between words as pauses."
        .to_string()
}

/// Wraps conversation content via the chat endpoint; the model's chat template
/// is applied server-side with `--jinja`, so Qwen thinking mode is suppressed.

/// Splits and clamps free text into breath-sized bubbles for a request.
fn bubbles_from(text: &str, request: &BarkRequest) -> Vec<String> {
    let bubbles = split_into_bubbles(text, BUBBLE_CHAR_CAP);
    clamp_bubbles(bubbles, request.bubbles_cap.max(1), request.max_chars)
}

/// Splits a response into bubbles on newlines and sentence boundaries.
fn split_into_bubbles(text: &str, max_bubble: usize) -> Vec<String> {
    let max_bubble = max_bubble.max(16);
    let mut out: Vec<String> = Vec::new();

    for raw in text.split('\n') {
        let stripped = strip_meta_tokens(raw);
        let stripped = strip_bracket_spans(&stripped);
        let line = sanitize_line(&stripped);
        if line.is_empty() || !is_spoken_line(&line) {
            continue;
        }

        let mut line_bubbles: Vec<String> = Vec::new();
        for sentence in sentences(&line) {
            for chunk in chunk_words(sentence, max_bubble) {
                let chunk = chunk.trim();
                // Drop degenerate bubbles: no letters at all (lone ".", "-", ...).
                if chunk.is_empty() || !chunk.chars().any(|c| c.is_alphabetic()) {
                    continue;
                }
                line_bubbles.push(chunk.to_string());
            }
        }

        // Keep fragments from being emitted as their own stubs.
        merge_short_bubbles(&mut line_bubbles, max_bubble);

        for chunk in line_bubbles {
            if out
                .last()
                .is_some_and(|prev| prev.eq_ignore_ascii_case(&chunk))
            {
                continue;
            }
            out.push(chunk);
        }
    }
    out
}

/// Merges bubbles shorter than [`MIN_BUBBLE_CHARS`] into an adjacent bubble when
/// the combined text still fits, so a complete thought is never split into an
/// orphaned fragment just because it crossed a clause or sentence break.
fn merge_short_bubbles(bubbles: &mut Vec<String>, max_bubble: usize) {
    let mut i = 0;
    while i < bubbles.len() {
        let len = bubbles[i].chars().count();
        if len < MIN_BUBBLE_CHARS {
            let fits_with_next =
                i + 1 < bubbles.len() && len + 1 + bubbles[i + 1].chars().count() <= max_bubble;
            if fits_with_next {
                let next = bubbles.remove(i + 1);
                bubbles[i] = format!("{} {}", bubbles[i].trim_end(), next.trim_start());
                continue;
            }
            let fits_with_prev = i > 0 && bubbles[i - 1].chars().count() + 1 + len <= max_bubble;
            if fits_with_prev {
                let current = bubbles.remove(i);
                bubbles[i - 1] = format!("{} {}", bubbles[i - 1].trim_end(), current.trim_start());
                continue;
            }
        }
        i += 1;
    }
}

/// Removes `<|...|>` chat-control tokens (thinking, end-of-turn, etc.).
fn strip_meta_tokens(text: &str) -> String {
    let mut s = text.to_string();
    for token in [
        "<|im_start|>",
        "<|im_end|>",
        "<|thinking|>",
        "<|endofthink|>",
        "<|endoftext|>",
    ] {
        s = s.replace(token, "");
    }
    s
}

/// Removes `[...]` spans (stage directions, speaker labels, BOS artifacts).
fn strip_bracket_spans(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    for ch in text.chars() {
        if ch == '[' {
            depth += 1;
        } else if ch == ']' {
            depth = depth.saturating_sub(1);
        } else if depth == 0 {
            out.push(ch);
        }
    }
    out
}

/// Whether a line is actual speech rather than a label, direction, or echo.
fn is_spoken_line(line: &str) -> bool {
    let low = line.trim().to_ascii_lowercase();
    !(low.starts_with("you:")
        || low.starts_with("stranger:")
        || low.starts_with("[/")
        || low.starts_with("a stranger ")
        || low.starts_with("you walk")
        || low.starts_with("you step")
        || low.starts_with("you giggle")
        || low.starts_with("you smile")
        || low.starts_with("you make")
        || low.starts_with("thinking")
        || low.contains("let me try to figure out")
        || low.contains("player's")
        || low.contains("[/inst]")
        || low.contains("<|im_start|>")
        || low.contains("<|im_end|>")
        || low.contains("insert response"))
}

fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, ch) in text.char_indices() {
        if matches!(ch, '.' | '!' | '?') {
            let end = i + ch.len_utf8();
            out.push(&text[start..end]);
            start = end;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    if out.is_empty() && !text.is_empty() {
        out.push(text);
    }
    out
}

fn chunk_words(text: &str, max: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut last_space = 0;
    for (i, ch) in text.char_indices() {
        if ch == ' ' {
            last_space = i;
        }
        if i - start >= max {
            let split = if last_space > start { last_space } else { i };
            out.push(&text[start..split]);
            start = split + 1;
            last_space = split;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Drops bubbles beyond the cap or the total character budget.
fn clamp_bubbles(bubbles: Vec<String>, bubbles_cap: usize, max_chars: usize) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut total = 0usize;

    for bubble in bubbles {
        if kept.len() >= bubbles_cap {
            break;
        }
        let len = bubble.chars().count();
        if kept.is_empty() {
            // Always keep the first bubble, but never exceed the budget.
            let first = if len > max_chars {
                truncate(&bubble, max_chars)
            } else {
                bubble
            };
            total += first.chars().count();
            kept.push(first);
            continue;
        }
        if total + len > max_chars {
            break;
        }
        total += len;
        kept.push(bubble);
    }

    kept
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Strips BOS/artifact tokens like `[??NAME]`, control chars, and characters
/// outside Latin-1 (multilingual bleeding), and fuses spaces.
fn sanitize_line(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    for ch in text.chars() {
        let in_latin1 = ch <= '\u{00FF}';
        if ch.is_control() || (!in_latin1 && !ALLOWED_TYPOGRAPHY.contains(&ch)) {
            cleaned.push(' ');
        } else {
            cleaned.push(ch);
        }
    }

    let mut collapsed = String::new();
    let mut prev_space = false;
    for ch in cleaned.chars() {
        if ch == ' ' {
            if !prev_space {
                collapsed.push(ch);
            }
            prev_space = true;
        } else {
            collapsed.push(ch);
            prev_space = false;
        }
    }

    let cleaned = strip_leading_tokens(collapsed)
        .trim_matches('"')
        .trim()
        .to_string();
    separate_glued_words(&cleaned)
}

/// Typographic punctuation kept even though it lives outside Latin-1, because
/// the harness asks for em-dashes/ellipses and models commonly emit curly quotes.
const ALLOWED_TYPOGRAPHY: [char; 7] = [
    '\u{2013}', // en dash
    '\u{2014}', // em dash
    '\u{2026}', // ellipsis
    '\u{2018}', // left single quote
    '\u{2019}', // right single quote
    '\u{201C}', // left double quote
    '\u{201D}', // right double quote
];

/// Inserts a space where an uppercase letter is glued directly to a lowercase
/// letter (e.g. `swappingPrincipal` → `swapping Principal`), catching
/// tokenization artifacts that are not BOS tokens.
fn separate_glued_words(text: &str) -> String {
    static GLUED: OnceLock<Regex> = OnceLock::new();
    let re = GLUED.get_or_init(|| Regex::new(r"([a-z])([A-Z])").expect("valid glue regex"));
    re.replace_all(text, "$1 $2").into_owned()
}

fn strip_leading_tokens(mut text: String) -> String {
    loop {
        let trimmed = text.trim_start().to_string();
        if trimmed.starts_with('[') {
            if let Some(end) = trimmed.find(']') {
                if end <= 16 {
                    text = trimmed[end + 1..].to_string();
                    continue;
                }
            }
        }
        return trimmed;
    }
}

/// Selects the bark provider for the given config, always keeping authored
/// barks as an offline fallback.
pub fn select_bark_provider(config: &ModelConfig) -> Box<dyn BarkProvider> {
    let fallback: Box<dyn BarkProvider> = Box::new(
        AuthoredProvider::load_from_dir(DIALOGUE_DATA_DIR)
            .unwrap_or_else(|err| panic!("failed to load bark data: {err}")),
    );

    if !config.is_sidecar_enabled() {
        return fallback;
    }
    if !config.llama_server_path.is_file() || !config.model_path.is_file() {
        bevy::log::warn!("llm sidecar configured but files are missing; using authored barks");
        return fallback;
    }

    Box::new(SidecarProvider::new(config, fallback))
}

fn fill(template: &str, request: &BarkRequest) -> String {
    let facts = &request.facts;
    template
        .replace("{name}", &request.speaker_name)
        .replace("{mood}", &facts.mood)
        .replace("{goal}", &facts.goal)
        .replace(
            "{want}",
            facts.want.as_deref().unwrap_or("something better"),
        )
        .replace(
            "{obstacle}",
            facts.obstacle.as_deref().unwrap_or("the usual trouble"),
        )
        .replace("{secret}", facts.secret.as_deref().unwrap_or("a secret"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::llm::request::{
        BarkFacts, ConversationBeat, DepthLevel, SpeakerKind,
    };

    fn request(kind: BarkKind, seed: u64) -> BarkRequest {
        BarkRequest {
            speaker_id: 3,
            speaker_name: "Alra".to_string(),
            kind,
            depth: DepthLevel::Teaser,
            kind_of_character: SpeakerKind::Nuanced,
            tone_register: "reticent, precise".to_string(),
            player_message: None,
            facts: BarkFacts {
                mood: "Brooding".to_string(),
                goal: "Fame".to_string(),
                want: Some("a quiet life".to_string()),
                obstacle: Some("a secret debt".to_string()),
                secret: Some("a hidden rival".to_string()),
                links: Vec::new(),
            },
            bubbles_cap: 2,
            max_chars: 140,
            turn_index: 0,
            turn_cap: 2,
            conversation: Vec::new(),
            seed,
        }
    }

    #[test]
    fn authored_provider_returns_bubbles() {
        let provider = AuthoredProvider::load_from_dir(DIALOGUE_DATA_DIR)
            .expect("data/dialogue/barks.json should load");
        let response = provider.generate(&request(BarkKind::Greeting, 1));
        assert!(!response.bubbles.is_empty());
        let total: usize = response.bubbles.iter().map(|b| b.chars().count()).sum();
        assert!(total <= 140);
    }

    #[test]
    fn authored_provider_respects_budgets() {
        let provider = AuthoredProvider::load_from_dir(DIALOGUE_DATA_DIR).unwrap();
        let mut request = request(BarkKind::Greeting, 2);
        request.max_chars = 30;
        request.bubbles_cap = 1;
        let response = provider.generate(&request);
        assert!(response.bubbles.len() <= 1);
        let total: usize = response.bubbles.iter().map(|b| b.chars().count()).sum();
        assert!(total <= 30 + 1); // allow the ellipsis
    }

    #[test]
    fn mock_provider_is_deterministic() {
        let provider = MockProvider;
        let a = provider.generate(&request(BarkKind::ThreadOpened, 5));
        let b = provider.generate(&request(BarkKind::ThreadOpened, 5));
        assert_eq!(a, b);
    }

    #[test]
    fn bubbles_split_into_breath_sized_chunks() {
        let long = "This is a long rambling response where a person keeps on talking and talking without ever stopping to breathe which is exactly what we do not want to happen at all in this simulation.";
        let bubbles = split_into_bubbles(long, BUBBLE_CHAR_CAP);
        for bubble in &bubbles {
            assert!(bubble.chars().count() <= BUBBLE_CHAR_CAP);
        }
        assert!(bubbles.len() > 1);
    }

    #[test]
    fn sanitize_strips_artifact_tokens_and_controls() {
        assert_eq!(
            sanitize_line("[??GRETA] \"every stroke is mine.\""),
            "every stroke is mine."
        );
        assert_eq!(sanitize_line("line one\nline two"), "line one line two");
    }

    #[test]
    fn system_message_demands_complete_thoughts() {
        let system = build_system_message();
        assert!(system.contains("Complete thoughts only"));
        assert!(system.contains("No sentence fragments"));
        assert!(system.contains("Never end a bubble mid-thought"));
    }

    #[test]
    fn short_fragments_merge_into_one_complete_bubble() {
        let bubbles =
            split_into_bubbles("Hm, not really. Neri's. tricky, you know?", BUBBLE_CHAR_CAP);
        assert_eq!(bubbles.len(), 1);
        assert!(bubbles[0].chars().count() >= MIN_BUBBLE_CHARS);
    }

    #[test]
    fn glued_words_are_separated() {
        assert_eq!(
            sanitize_line("swappingPrincipal Thompson's chair"),
            "swapping Principal Thompson's chair"
        );
    }

    #[test]
    fn non_latin1_characters_are_removed() {
        assert_eq!(sanitize_line("I feel 沉重 today"), "I feel today");
    }

    #[test]
    fn allowed_typography_survives_sanitizing() {
        assert_eq!(sanitize_line("Wait — I — hmm…"), "Wait — I — hmm…");
    }

    #[test]
    fn system_message_sets_pause_punctuation() {
        let system = build_system_message();
        assert!(system.contains("Use em-dashes or ellipses for dramatic pauses"));
        assert!(system.contains("Never use isolated periods between words as pauses"));
    }

    #[test]
    fn labels_and_stage_directions_are_filtered() {
        let bubbles = split_into_bubbles(
            "You: hi there.\n[*nods*] I'm fine.\n[Boko Gable:] Right.",
            BUBBLE_CHAR_CAP,
        );
        assert_eq!(bubbles, vec!["I'm fine.", "Right."]);
    }

    #[test]
    fn bracket_spans_and_duplicate_bubbles_are_removed() {
        let bubbles = split_into_bubbles(
            "[IN THE MARKET] Hey there.\nHey there.\n[/INST]",
            BUBBLE_CHAR_CAP,
        );
        assert_eq!(bubbles, vec!["Hey there."]);
    }

    #[test]
    fn degenerate_bubbles_are_filtered() {
        let bubbles = split_into_bubbles(".\n-\nHola!", BUBBLE_CHAR_CAP);
        assert_eq!(bubbles, vec!["Hola!"]);
    }

    #[test]
    fn instruction_intro_avoids_meta_wording() {
        let prompt = build_instruction(&request(BarkKind::Greeting, 1));
        assert!(prompt.contains("resident of a quiet little town"));
        assert!(!prompt.contains("fictional character"));
    }

    #[test]
    fn system_message_bans_reasoning_and_meta() {
        let system = build_system_message();
        assert!(system.contains("internal reasoning"));
        assert!(system.contains("Never mention the simulation"));
    }

    #[test]
    fn thinking_preamble_is_filtered() {
        let bubbles = split_into_bubbles(
            "<|thinking|> thinking\nOkay, let me try to figure out what to say.\nHey there!",
            BUBBLE_CHAR_CAP,
        );
        assert_eq!(bubbles, vec!["Hey there!"]);
    }

    #[test]
    fn depth_nudges_encourage_disclosure_except_caricatures() {
        let mut req = request(BarkKind::Greeting, 1);
        req.depth = DepthLevel::Arc;
        assert!(build_instruction(&req).contains("earned real depth"));

        req.depth = DepthLevel::Arc;
        req.kind_of_character = SpeakerKind::Caricature;
        assert!(!build_instruction(&req).contains("earned real depth"));
    }

    #[test]
    fn conversation_beats_flow_into_instruction() {
        let mut request = request(BarkKind::Greeting, 3);
        request.conversation = vec![ConversationBeat {
            speaker: "Alra".to_string(),
            text: "hey.".to_string(),
        }];
        let prompt = build_instruction(&request);
        assert!(prompt.contains("hey."));
        assert!(prompt.contains("no line over 15 words"));
    }

    #[test]
    fn instruction_lists_story_links_at_teaser_and_above() {
        let mut req = request(BarkKind::Greeting, 1);
        req.facts.links = vec!["Eleanor Vale".to_string()];

        req.depth = DepthLevel::Teaser;
        assert!(build_instruction(&req).contains("Eleanor Vale"));

        req.depth = DepthLevel::Seed;
        assert!(!build_instruction(&req).contains("Eleanor Vale"));
    }

    #[test]
    fn sidecar_falls_back_when_server_cannot_start() {
        let config = ModelConfig {
            mode: crate::infrastructure::llm::LlmMode::Sidecar,
            llama_server_path: std::path::PathBuf::from("does-not-exist"),
            model_path: std::path::PathBuf::from("does-not-exist"),
            port: 1,
            ..Default::default()
        };
        let fallback: Box<dyn BarkProvider> =
            Box::new(AuthoredProvider::load_from_dir(DIALOGUE_DATA_DIR).unwrap());
        let provider = SidecarProvider::new(&config, fallback);
        let response = provider.generate(&request(BarkKind::Greeting, 7));
        assert!(!response.bubbles.is_empty());
    }
}
