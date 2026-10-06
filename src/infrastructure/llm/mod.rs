//! LLM integration. The LLM provides narrative voice only and may never mutate
//! authoritative game state. See `docs/decisions/0002-llm-is-not-authority.md`.

pub mod provider;
pub mod request;
pub mod response;

use std::path::PathBuf;

use bevy::prelude::*;

/// Which voice backend to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlmMode {
    /// Use the sidecar if its binary and model files exist, else templates.
    Auto,
    /// Always use authored templates (no sidecar).
    Templates,
    /// Always use the sidecar; missing files are an error -> template fallback.
    Sidecar,
}

/// Prompt template family expected by the model's chat format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatFormat {
    /// Microsoft Phi family (`[INST] ... [/INST]`).
    Phi,
    /// Qwen family (`<|im_start|>user ... <|im_start|>assistant`).
    Qwen,
}

impl From<&str> for ChatFormat {
    fn from(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "phi" => ChatFormat::Phi,
            "qwen" => ChatFormat::Qwen,
            _ => ChatFormat::Phi,
        }
    }
}

/// Configuration for the local LLM sidecar.
#[derive(Resource, Debug, Clone)]
pub struct ModelConfig {
    pub mode: LlmMode,
    pub chat_format: ChatFormat,
    pub llama_server_path: PathBuf,
    pub model_path: PathBuf,
    pub port: u16,
    pub timeout_ms: u64,
    pub ctx_size: u32,
    pub n_predict: u32,
    /// CPU/GPU layer split for the sidecar (-1 = auto, 99 = all GPU).
    pub n_gpu_layers: i32,
}

impl Default for ModelConfig {
    fn default() -> Self {
        let server = if cfg!(windows) {
            "models/llama-server.exe"
        } else {
            "models/llama-server"
        };
        Self {
            mode: LlmMode::Auto,
            chat_format: ChatFormat::Qwen,
            llama_server_path: PathBuf::from(server),
            model_path: PathBuf::from("models/qwen2.5-7b-instruct-q4_k_m-00001-of-00002.gguf"),
            port: 8099,
            timeout_ms: 30_000,
            ctx_size: 2048,
            n_predict: 64,
            n_gpu_layers: 99,
        }
    }
}

impl ModelConfig {
    /// True when the sidecar should be used.
    pub fn is_sidecar_enabled(&self) -> bool {
        match self.mode {
            LlmMode::Sidecar => true,
            LlmMode::Templates => false,
            LlmMode::Auto => {
                self.llama_server_path.is_file() && self.model_path.is_file()
            }
        }
    }

    /// Reads overrides from the environment, falling back to defaults.
    ///
    /// - `SIMULACRUM_LLM_MODE` = `auto` | `templates` | `sidecar`
    /// - `SIMULACRUM_LLAMA_SERVER` = path to the llama-server binary
    /// - `SIMULACRUM_LLM_MODEL` = path to the GGUF model
    /// - `SIMULACRUM_LLM_PORT` = port for the sidecar
    /// - `SIMULACRUM_LLM_CHAT` = `phi` | `qwen` (prompt template family)
    /// - `SIMULACRUM_LLM_NGL` = GPU layers for the sidecar (-1 auto, 99 all)
    pub fn from_env() -> Self {
        let mut config = Self::default();
        if let Ok(mode) = std::env::var("SIMULACRUM_LLM_MODE") {
            config.mode = match mode.to_ascii_lowercase().as_str() {
                "templates" => LlmMode::Templates,
                "sidecar" => LlmMode::Sidecar,
                _ => LlmMode::Auto,
            };
        }
        if let Ok(path) = std::env::var("SIMULACRUM_LLAMA_SERVER") {
            config.llama_server_path = PathBuf::from(path);
        }
        if let Ok(path) = std::env::var("SIMULACRUM_LLM_MODEL") {
            config.model_path = PathBuf::from(path);
        }
        if let Ok(port) = std::env::var("SIMULACRUM_LLM_PORT") {
            if let Ok(port) = port.parse() {
                config.port = port;
            }
        }
        if let Ok(chat) = std::env::var("SIMULACRUM_LLM_CHAT") {
            config.chat_format = ChatFormat::from(chat.as_str());
        }
        if let Ok(ngl) = std::env::var("SIMULACRUM_LLM_NGL") {
            if let Ok(ngl) = ngl.parse() {
                config.n_gpu_layers = ngl;
            }
        }
        config
    }
}