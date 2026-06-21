//! # Expert 引擎（大模型）
//!
//! 使用重量级模型进行代码生成、复杂推理和工具调用。
//!
//! [✔️ 已确认] 默认模型: DeepSeek-R1:7B ↔ Qwen3-8B-Coder（可配置切换）
//!
//! # 职责
//!
//! 1. **代码生成**: 根据用户需求生成 Go/TS/Rust/SQL/Lua/Python 代码
//! 2. **API 调用**: 结合 Swagger 工具上下文生成 API 调用
//! 3. **代码审查**: 审查用户编写的代码并给出改进建议
//! 4. **多步推理**: 复杂任务的分解与逐步解决

use tracing::{debug, info};

use super::provider::create_provider;
use super::{ChatMessage, CompletionConfig, LlmError, LlmProvider, ModelCapability};

/// Expert 引擎（大模型）
///
/// 封装对大模型的调用，提供代码生成和复杂推理能力。
pub struct ExpertEngine {
    /// LLM Provider
    provider: Box<dyn LlmProvider>,
    /// 系统提示词模板
    system_prompt: String,
    /// 模型配置
    config: CompletionConfig,
    /// Swagger API 工具上下文（可选）
    swagger_context: Option<String>,
}

impl ExpertEngine {
    /// 创建新的 Expert 引擎
    ///
    /// # 参数
    /// * `api_base` — API 端点地址
    /// * `api_key` — API 密钥（可选）
    /// * `model_name` — 模型名称
    /// * `system_prompt` — 系统提示词
    /// * `temperature` — 温度参数（代码生成建议 0.2~0.3）
    /// * `max_tokens` — 最大 Token 数
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        api_base: &str,
        api_key: Option<&str>,
        model_name: &str,
        system_prompt: String,
        temperature: f32,
        max_tokens: u32,
    ) -> Self {
        let capabilities = vec![
            ModelCapability::Text,
            ModelCapability::FunctionCalling,
        ];

        let provider = create_provider(api_base, api_key, model_name, capabilities);

        Self {
            provider,
            system_prompt: system_prompt.clone(),
            config: CompletionConfig {
                temperature,
                max_tokens,
                top_p: 0.95,
                stop_sequences: Vec::new(),
                system_prompt: Some(system_prompt),
            },
            swagger_context: None,
        }
    }

    /// 使用默认配置创建 Expert 引擎
    ///
    /// 从 AppConfig 中的 expert_model 提取配置。
    pub fn from_config(
        config: &crate::config::AppConfig,
        system_prompt: String,
    ) -> Self {
        Self::new(
            &config.expert_model.api_base,
            config.expert_model.api_key.as_deref(),
            &config.expert_model.model_name,
            system_prompt,
            config.expert_model.temperature,
            config.expert_model.max_tokens,
        )
    }

    /// 注册 Swagger API 工具上下文
    ///
    /// 将 Swagger API 工具定义注入到系统提示词中，使 LLM 了解可用的 API 接口。
    pub fn register_swagger_context(&mut self, context: &str) {
        self.swagger_context = Some(context.to_string());
        info!("Expert 引擎已注册 Swagger 工具上下文");
    }

    /// 生成专家回复（代码/API调用/技术方案）
    ///
    /// # 参数
    /// * `system_context` — 系统上下文（含沙箱能力说明、Swagger API 工具）
    /// * `history` — 会话历史
    /// * `task_type` — 任务类型（由 analyze_task 检测）
    /// * `message` — 用户当前消息
    ///
    /// # 返回
    /// LLM 生成的回复文本
    pub async fn expert_response(
        &mut self,
        system_context: &str,
        history: &[crate::memory::tenant::Message],
        task_type: &str,
        message: &str,
    ) -> Result<String, LlmError> {
        // 构建完整系统提示词
        let mut full_prompt = self.system_prompt.clone();

        // 注入系统上下文
        if !system_context.is_empty() {
            full_prompt.push_str("\n\n## 系统上下文\n\n");
            full_prompt.push_str(system_context);
        }

        // 注入 Swagger API 工具上下文
        if let Some(swagger_ctx) = &self.swagger_context {
            full_prompt.push_str("\n\n## 可用的 API 工具\n\n");
            full_prompt.push_str(swagger_ctx);
        }

        // 注入任务类型
        full_prompt.push_str(&format!("\n\n## 当前任务类型\n\n{}\n", task_type));

        // 构建消息列表
        let mut messages = vec![ChatMessage::system(&full_prompt)];

        // 添加会话历史（最近 6 条，Expert 模式关注当前任务）
        for msg in history.iter().rev().take(6).rev() {
            match msg.role.as_str() {
                "user" => messages.push(ChatMessage::user(&msg.content)),
                "assistant" => messages.push(ChatMessage::assistant(&msg.content)),
                _ => messages.push(ChatMessage::system(&msg.content)),
            }
        }

        // 添加当前用户消息
        messages.push(ChatMessage::user(message));

        self.config.system_prompt = Some(full_prompt);

        debug!(
            "ExpertEngine 调用: model={}, task_type={}, history_len={}",
            self.provider.model_name(),
            task_type,
            history.len()
        );

        let response = self.provider.complete(&messages, &self.config).await?;

        Ok(response.content)
    }

    /// 代码审查
    ///
    /// 调用大模型审查代码质量、安全性和最佳实践。
    ///
    /// # 参数
    /// * `code` — 要审查的代码
    /// * `language` — 编程语言
    ///
    /// # 返回
    /// 代码审查建议
    pub async fn review_code(
        &mut self,
        code: &str,
        language: &str,
    ) -> Result<String, LlmError> {
        let review_prompt = format!(
            r#"你是一个代码审查专家。请审查以下 {} 代码，关注：

1. **代码正确性** — 是否存在逻辑错误
2. **安全性** — 是否有安全漏洞
3. **性能** — 是否存在性能问题
4. **最佳实践** — 是否符合语言惯例
5. **可读性** — 命名、注释、结构

请给出具体的改进建议。

```{}
{}
```"#,
            language, language, code
        );

        let messages = vec![
            ChatMessage::system("你是一个专业的代码审查专家。给出具体、可操作的改进建议。"),
            ChatMessage::user(&review_prompt),
        ];

        let config = CompletionConfig {
            temperature: 0.2, // 低温度保证一致性
            max_tokens: 4096,
            top_p: 0.9,
            stop_sequences: Vec::new(),
            system_prompt: Some("你是一个专业的代码审查专家。".to_string()),
        };

        let response = self.provider.complete(&messages, &config).await?;
        Ok(response.content)
    }

    /// 获取模型名称
    pub fn model_name(&self) -> &str {
        self.provider.model_name()
    }

    /// 获取提供商名称
    pub fn provider_name(&self) -> &str {
        self.provider.provider_name()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;

    fn create_test_engine() -> ExpertEngine {
        let config = AppConfig::default();
        ExpertEngine::from_config(&config, "你是一个编程专家。".to_string())
    }

    #[test]
    fn test_engine_creation() {
        let engine = create_test_engine();
        assert_eq!(engine.model_name(), "Qwen/Qwen2.5-VL-3B-Instruct");
        assert_eq!(engine.provider_name(), "openai-compat");
    }

    #[test]
    fn test_swagger_context_registration() {
        let mut engine = create_test_engine();
        assert!(engine.swagger_context.is_none());

        engine.register_swagger_context("可用 API: GET /api/users");
        assert!(engine.swagger_context.is_some());
        assert_eq!(
            engine.swagger_context.as_deref().unwrap(),
            "可用 API: GET /api/users"
        );
    }

    #[test]
    fn test_expert_engine_capabilities() {
        let engine = create_test_engine();
        assert_eq!(engine.model_name(), "Qwen/Qwen2.5-VL-3B-Instruct");
        assert_eq!(engine.provider_name(), "openai-compat");
    }
}
