//! # LLM 集成核心模块
//!
//! 提供统一的 LLM 调用抽象层，支持多种模型提供商（Ollama / OpenAI Compat / Anthropic）。
//!
//! # 双引擎架构 [✔️ 已确认]
//!
//! 项目采用双引擎架构：
//! - **Chat 引擎（小模型）**: Qwen2.5:0.5b 或类似轻量模型，用于意图识别、对话引导
//! - **Expert 引擎（大模型）**: DeepSeek-R1:7B / Qwen3-8B-Coder，用于代码生成、复杂推理
//!
//! # 架构设计
//!
//! ```text
//! Agent (Chat/Expert)  ──→  ChatEngine / ExpertEngine
//!                              │
//!                              ▼
//!                         LlmProvider trait
//!                              │
//!                    ┌─────────┴──────────┐
//!                    ▼                    ▼
//!              OllamaProvider      OpenAICompatProvider
//! ```
//!
//! [✔️ 已确认] LLM 框架: rig v0.39（原生支持 Ollama / OpenAI Compat / Anthropic Provider）

pub mod chat;
pub mod expert;
pub mod prompt;
pub mod provider;

use std::time::Duration;

use serde::{Deserialize, Serialize};

// ================================================================
// 核心类型定义
// ================================================================

/// LLM 调用响应
#[derive(Debug, Clone)]
pub struct LlmResponse {
    /// 生成的文本内容
    pub content: String,
    /// 输入 Token 数（部分模型支持）
    pub input_tokens: Option<u32>,
    /// 输出 Token 数（部分模型支持）
    pub output_tokens: Option<u32>,
    /// 推理耗时
    pub duration: Duration,
    /// 是否包含工具调用
    pub has_tool_calls: bool,
    /// 工具调用列表
    pub tool_calls: Vec<ToolCall>,
}

impl LlmResponse {
    /// 创建一个简单的文本响应（无 Token 统计）
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            input_tokens: None,
            output_tokens: None,
            duration: Duration::default(),
            has_tool_calls: false,
            tool_calls: Vec::new(),
        }
    }
}

/// 工具调用信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    /// 工具名称
    pub name: String,
    /// 工具参数（JSON）
    pub arguments: serde_json::Value,
}

/// 聊天消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// 消息角色
    pub role: String,
    /// 消息内容
    pub content: String,
}

impl ChatMessage {
    /// 创建系统角色消息
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: content.into(),
        }
    }

    /// 创建用户角色消息
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    /// 创建助手角色消息
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

/// 补全配置
#[derive(Debug, Clone)]
pub struct CompletionConfig {
    /// 温度参数 (0.0 ~ 2.0)
    pub temperature: f32,
    /// 最大生成 Token 数
    pub max_tokens: u32,
    /// Top P 采样
    pub top_p: f32,
    /// 停止序列
    pub stop_sequences: Vec<String>,
    /// 系统消息
    pub system_prompt: Option<String>,
}

impl Default for CompletionConfig {
    fn default() -> Self {
        Self {
            temperature: 0.7,
            max_tokens: 4096,
            top_p: 0.9,
            stop_sequences: Vec::new(),
            system_prompt: None,
        }
    }
}

/// 模型提供商类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ModelProvider {
    /// 本地 Ollama 服务
    Ollama,
    /// OpenAI API 兼容 (含 vLLM, TGI, DeepSeek 等)
    OpenAICompat,
    /// Anthropic Claude API
    Anthropic,
    /// 自定义提供商
    Custom(String),
}

impl std::fmt::Display for ModelProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModelProvider::Ollama => write!(f, "ollama"),
            ModelProvider::OpenAICompat => write!(f, "openai-compat"),
            ModelProvider::Anthropic => write!(f, "anthropic"),
            ModelProvider::Custom(name) => write!(f, "custom({})", name),
        }
    }
}

/// 模型能力标识
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ModelCapability {
    /// 纯文本
    Text,
    /// 图片理解 (如 llava, qwen-vl)
    Vision,
    /// 工具调用
    FunctionCalling,
    /// 向量嵌入
    Embedding,
}

/// LLM 调用错误
#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    /// 提供商错误
    #[error("Provider 错误: {0}")]
    ProviderError(String),
    /// 网络错误
    #[error("网络错误: {0}")]
    NetworkError(String),
    /// 认证错误
    #[error("认证错误: {0}")]
    AuthError(String),
    /// 速率限制
    #[error("速率限制: {0}")]
    RateLimit(String),
    /// 模型不可用
    #[error("模型不可用: {0}")]
    ModelUnavailable(String),
    /// 配置错误
    #[error("配置错误: {0}")]
    ConfigError(String),
    /// 超时
    #[error("请求超时")]
    Timeout,
    /// 未知错误
    #[error("未知错误: {0}")]
    Unknown(String),
}

/// LLM 提供商抽象接口
///
/// 所有模型提供商（Ollama / OpenAI / Anthropic）都实现此接口。
#[async_trait::async_trait]
pub trait LlmProvider: Send + Sync {
    /// 获取提供商名称
    fn provider_name(&self) -> &str;

    /// 获取模型名称
    fn model_name(&self) -> &str;

    /// 获取模型能力列表
    fn capabilities(&self) -> &[ModelCapability];

    /// 简单的文本补全
    ///
    /// 发送消息列表并获取回复。
    async fn complete(
        &mut self,
        messages: &[ChatMessage],
        config: &CompletionConfig,
    ) -> Result<LlmResponse, LlmError>;
}

/// 意图识别结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentResult {
    /// 目标模式
    pub target: String,
    /// 置信度 (0.0 ~ 1.0)
    pub confidence: f32,
    /// 意图描述
    pub intent: String,
}

/// 查询是否支持 LLM 功能
pub fn is_llm_available() -> bool {
    cfg!(feature = "llm")
}

/// 从 API base URL 推断提供商类型
pub fn infer_provider(api_base: &str) -> ModelProvider {
    let lower = api_base.to_lowercase();
    if lower.contains("ollama") || lower.contains("11434") {
        ModelProvider::Ollama
    } else if lower.contains("anthropic") || lower.contains("claude") {
        ModelProvider::Anthropic
    } else {
        ModelProvider::OpenAICompat
    }
}
