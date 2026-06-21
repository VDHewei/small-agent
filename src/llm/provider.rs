//! # LLM Provider 适配层
//!
//! 基于 rig v0.39 框架封装多个模型提供商，统一通过 LlmProvider trait 对外暴露。
//!
//! [✔️ 已确认] LLM 框架: rig v0.39
//! [✔️ 已确认] 开发阶段优先使用 Ollama Provider

use async_trait::async_trait;
use rig::client::completion::CompletionClient;
use rig::completion::Prompt;
use tracing::{debug, info};

use super::{ChatMessage, CompletionConfig, LlmError, LlmProvider, ModelCapability};

// ================================================================
// Ollama Provider
// ================================================================

/// Ollama Provider 适配器
pub struct OllamaProvider {
    model_name: String,
    api_base: String,
    capabilities: Vec<ModelCapability>,
}

impl OllamaProvider {
    pub fn new(
        api_base: impl Into<String>,
        model_name: impl Into<String>,
        capabilities: Vec<ModelCapability>,
    ) -> Self {
        Self {
            model_name: model_name.into(),
            api_base: api_base.into(),
            capabilities,
        }
    }

    /// 创建 rig agent 并调用
    async fn call_rig_agent(
        &self,
        system_prompt: Option<&str>,
        user_message: &str,
        temperature: f32,
        max_tokens: u32,
    ) -> Result<String, LlmError> {
        let base_url = self.api_base.trim_end_matches('/');
        info!(
            "Ollama 请求: base_url={}, model={}",
            base_url, self.model_name
        );

        let client = rig::providers::ollama::Client::builder()
            .api_key(rig::client::Nothing)
            .base_url(base_url)
            .build()
            .map_err(|e| LlmError::ProviderError(format!("创建 Ollama 客户端失败: {}", e)))?;

        let mut agent_builder = client.agent(&self.model_name);

        if let Some(prompt) = system_prompt {
            agent_builder = agent_builder.preamble(prompt);
        }

        let agent = agent_builder
            .temperature(temperature.into())
            .max_tokens(max_tokens as u64)
            .build();

        agent
            .prompt(user_message)
            .await
            .map_err(|e| {
                let err_str = e.to_string();
                if err_str.contains("timeout") {
                    LlmError::Timeout
                } else if err_str.contains("model") && err_str.contains("not found") {
                    LlmError::ModelUnavailable(err_str)
                } else {
                    LlmError::ProviderError(err_str)
                }
            })
    }
}

#[async_trait]
impl LlmProvider for OllamaProvider {
    fn provider_name(&self) -> &str {
        "ollama"
    }
    fn model_name(&self) -> &str {
        &self.model_name
    }
    fn capabilities(&self) -> &[ModelCapability] {
        &self.capabilities
    }

    async fn complete(
        &mut self,
        _messages: &[ChatMessage],
        config: &CompletionConfig,
    ) -> Result<super::LlmResponse, LlmError> {
        let user_message = _messages
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
            .unwrap_or("");

        let start = std::time::Instant::now();

        let response = self
            .call_rig_agent(
                config.system_prompt.as_deref(),
                user_message,
                config.temperature,
                config.max_tokens,
            )
            .await?;

        let duration = start.elapsed();
        debug!(
            "Ollama 调用成功: model={}, 长度={}, 耗时={:?}",
            self.model_name,
            response.len(),
            duration
        );

        Ok(super::LlmResponse {
            content: response,
            input_tokens: None,
            output_tokens: None,
            duration,
            has_tool_calls: false,
            tool_calls: Vec::new(),
        })
    }
}

// ================================================================
// OpenAI Compat Provider
// ================================================================

/// OpenAI 兼容 Provider 适配器
pub struct OpenAICompatProvider {
    model_name: String,
    api_base: String,
    api_key: String,
    capabilities: Vec<ModelCapability>,
}

impl OpenAICompatProvider {
    pub fn new(
        api_base: impl Into<String>,
        api_key: impl Into<String>,
        model_name: impl Into<String>,
        capabilities: Vec<ModelCapability>,
    ) -> Self {
        Self {
            model_name: model_name.into(),
            api_base: api_base.into(),
            api_key: api_key.into(),
            capabilities,
        }
    }

    async fn call_rig_agent(
        &self,
        system_prompt: Option<&str>,
        user_message: &str,
        temperature: f32,
        max_tokens: u32,
    ) -> Result<String, LlmError> {
        let base_url = self.api_base.trim_end_matches('/').to_string();
        info!(
            "OpenAI Compat 请求: base_url={}, model={}",
            base_url, self.model_name
        );

        let client = rig::providers::openai::Client::builder()
            .api_key(self.api_key.clone())
            .base_url(&base_url)
            .build()
            .map_err(|e| LlmError::ProviderError(format!("创建 OpenAI 客户端失败: {}", e)))?;

        let mut agent_builder = client.agent(&self.model_name);

        if let Some(prompt) = system_prompt {
            agent_builder = agent_builder.preamble(prompt);
        }

        let agent = agent_builder
            .temperature(temperature.into())
            .max_tokens(max_tokens as u64)
            .build();

        agent
            .prompt(user_message)
            .await
            .map_err(|e| LlmError::ProviderError(e.to_string()))
    }
}

#[async_trait]
impl LlmProvider for OpenAICompatProvider {
    fn provider_name(&self) -> &str {
        "openai-compat"
    }
    fn model_name(&self) -> &str {
        &self.model_name
    }
    fn capabilities(&self) -> &[ModelCapability] {
        &self.capabilities
    }

    async fn complete(
        &mut self,
        _messages: &[ChatMessage],
        config: &CompletionConfig,
    ) -> Result<super::LlmResponse, LlmError> {
        let user_message = _messages
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
            .unwrap_or("");

        let start = std::time::Instant::now();

        let response = self
            .call_rig_agent(
                config.system_prompt.as_deref(),
                user_message,
                config.temperature,
                config.max_tokens,
            )
            .await?;

        let duration = start.elapsed();
        debug!(
            "OpenAI Compat 调用成功: model={}, 长度={}, 耗时={:?}",
            self.model_name,
            response.len(),
            duration
        );

        Ok(super::LlmResponse {
            content: response,
            input_tokens: None,
            output_tokens: None,
            duration,
            has_tool_calls: false,
            tool_calls: Vec::new(),
        })
    }
}

// ================================================================
// 工厂函数
// ================================================================

pub fn create_provider(
    api_base: &str,
    api_key: Option<&str>,
    model_name: &str,
    capabilities: Vec<ModelCapability>,
) -> Box<dyn LlmProvider> {
    let lower = api_base.to_lowercase();
    if lower.contains("11434") || lower.contains("ollama") {
        info!("创建 Ollama Provider: {} @ {}", model_name, api_base);
        Box::new(OllamaProvider::new(api_base, model_name, capabilities))
    } else {
        info!("创建 OpenAI Compat Provider: {} @ {}", model_name, api_base);
        Box::new(OpenAICompatProvider::new(
            api_base,
            api_key.unwrap_or(""),
            model_name,
            capabilities,
        ))
    }
}

/// 检查 LLM 服务是否可用
///
/// 依次尝试：
/// 1. `/health` — vLLM 原生健康检查
/// 2. `/v1/models` — OpenAI 兼容 API 模型列表
/// 3. `/api/tags` — Ollama 兼容（备选）
pub async fn check_llm_health(api_base: &str) -> Result<String, LlmError> {
    let base = api_base
        .trim_end_matches('/')
        .trim_end_matches("/v1");

    // 1) vLLM 原生 health 端点
    let health_url = format!("{}/health", base);
    match reqwest::get(&health_url).await {
        Ok(resp) if resp.status().is_success() => {
            return Ok(format!("vLLM 服务可用 ({})", base));
        }
        _ => {} // 继续尝试下一个
    }

    // 2) OpenAI 兼容 /v1/models
    let models_url = format!("{}/v1/models", base);
    match reqwest::get(&models_url).await {
        Ok(resp) if resp.status().is_success() => {
            return Ok(format!("LLM 服务可用 (OpenAI Compat, {})", base));
        }
        _ => {} // 继续尝试下一个
    }

    // 3) Ollama 兼容 /api/tags（备选）
    let tags_url = format!("{}/api/tags", base);
    match reqwest::get(&tags_url).await {
        Ok(resp) if resp.status().is_success() => {
            return Ok(format!("Ollama 服务可用 ({})", base));
        }
        Ok(resp) => Err(LlmError::ProviderError(format!("HTTP {}", resp.status()))),
        Err(e) if e.is_timeout() => Err(LlmError::Timeout),
        Err(e) => Err(LlmError::NetworkError(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_ollama_provider() {
        let provider = create_provider(
            "http://localhost:11434",
            None,
            "qwen2.5:0.5b",
            vec![ModelCapability::Text],
        );
        assert_eq!(provider.provider_name(), "ollama");
        assert_eq!(provider.model_name(), "qwen2.5:0.5b");
    }
}
