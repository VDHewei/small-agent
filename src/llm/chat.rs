//! # Chat 引擎（小模型）
//!
//! 使用轻量级模型进行意图识别和对话引导。
//!
//! [✔️ 已确认] 默认模型: Qwen2.5:0.5b
//!
//! # 职责
//!
//! 1. **意图识别**: 分析用户输入，判断是对话、查询还是需要 Expert 模式
//! 2. **对话回复**: 基于系统上下文和历史生成自然语言回复
//! 3. **模式路由**: 当检测到编程/API 需求时，建议切换到 Expert 模式

use tracing::{debug, info, warn};

use super::provider::create_provider;
use super::{ChatMessage, CompletionConfig, IntentResult, LlmError, LlmProvider};

/// Chat 引擎（小模型）
///
/// 封装了对小模型 LLM 的调用，提供意图识别和对话回复功能。
pub struct ChatEngine {
    /// LLM Provider
    provider: Box<dyn LlmProvider>,
    /// 系统提示词模板
    system_prompt: String,
    /// 模型配置
    config: CompletionConfig,
}

impl ChatEngine {
    /// 创建新的 Chat 引擎
    ///
    /// # 参数
    /// * `api_base` — API 端点地址
    /// * `api_key` — API 密钥（可选）
    /// * `model_name` — 模型名称
    /// * `system_prompt` — 系统提示词
    /// * `temperature` — 温度参数
    /// * `max_tokens` — 最大 Token 数
    pub fn new(
        api_base: &str,
        api_key: Option<&str>,
        model_name: &str,
        system_prompt: String,
        temperature: f32,
        max_tokens: u32,
    ) -> Self {
        let capabilities = vec![
            super::ModelCapability::Text,
            super::ModelCapability::FunctionCalling,
        ];

        let provider = create_provider(api_base, api_key, model_name, capabilities);

        Self {
            provider,
            system_prompt: system_prompt.clone(),
            config: CompletionConfig {
                temperature,
                max_tokens,
                top_p: 0.9,
                stop_sequences: Vec::new(),
                system_prompt: Some(system_prompt),
            },
        }
    }

    /// 使用默认配置创建 Chat 引擎
    ///
    /// 从 AppConfig 中的 chat_model 提取配置。
    pub fn from_config(
        config: &crate::config::AppConfig,
        system_prompt: String,
    ) -> Self {
        Self::new(
            &config.chat_model.api_base,
            config.chat_model.api_key.as_deref(),
            &config.chat_model.model_name,
            system_prompt,
            config.chat_model.temperature,
            config.chat_model.max_tokens,
        )
    }

    /// 生成对话回复
    ///
    /// # 参数
    /// * `system_context` — 系统上下文（知识库内容、技能列表等）
    /// * `history` — 会话历史
    /// * `message` — 用户当前消息
    ///
    /// # 返回
    /// LLM 生成的回复文本
    pub async fn chat_response(
        &mut self,
        system_context: &str,
        history: &[crate::memory::tenant::Message],
        message: &str,
    ) -> Result<String, LlmError> {
        // 构建完整系统提示词
        let full_prompt = if system_context.is_empty() {
            self.system_prompt.clone()
        } else {
            format!("{}\n\n## 当前上下文\n\n{}", self.system_prompt, system_context)
        };

        // 构建消息列表
        let mut messages = vec![ChatMessage::system(&full_prompt)];

        // 添加会话历史（最近 10 条）
        for msg in history.iter().rev().take(10).rev() {
            match msg.role.as_str() {
                "user" => messages.push(ChatMessage::user(&msg.content)),
                "assistant" => messages.push(ChatMessage::assistant(&msg.content)),
                _ => messages.push(ChatMessage::system(&msg.content)),
            }
        }

        // 添加当前用户消息
        messages.push(ChatMessage::user(message));

        // 更新配置中的系统提示词
        self.config.system_prompt = Some(full_prompt);

        debug!(
            "ChatEngine 调用: model={}, history_len={}, system_context_len={}",
            self.provider.model_name(),
            history.len(),
            system_context.len()
        );

        let response = self.provider.complete(&messages, &self.config).await?;

        Ok(response.content)
    }

    /// 意图识别 + 路由决策
    ///
    /// 使用小模型快速分析用户意图，判断是否应切换到 Expert 模式。
    ///
    /// # 返回
    /// - `Some(IntentResult)` — 成功识别意图
    /// - `None` — 识别失败
    pub async fn route_intent(&mut self, message: &str) -> Option<IntentResult> {
        let intent_prompt = format!(
            r#"你是一个意图识别器。分析用户输入，判断应该由 Chat 模式（对话引导/教学）还是 Expert 模式（编程/API调用/代码生成）处理。

用户输入: {}

请以 JSON 格式回复，只输出 JSON：
{{"target": "chat" 或 "expert", "confidence": 0.0~1.0, "intent": "简短意图描述"}}"#,
            message
        );

        let messages = vec![
            ChatMessage::system("你是一个精确的意图识别器，只输出 JSON。"),
            ChatMessage::user(message),
        ];

        let config = CompletionConfig {
            temperature: 0.1, // 低温度保证一致性
            max_tokens: 200,
            top_p: 0.9,
            stop_sequences: Vec::new(),
            system_prompt: Some(intent_prompt),
        };

        match self.provider.complete(&messages, &config).await {
            Ok(response) => {
                // 尝试从响应中解析 JSON
                let content = response.content.trim();
                // 提取 JSON 部分（可能包含在代码块中）
                let json_str = if let Some(start) = content.find('{') {
                    if let Some(end) = content.rfind('}') {
                        &content[start..=end]
                    } else {
                        content
                    }
                } else {
                    content
                };

                match serde_json::from_str::<IntentResult>(json_str) {
                    Ok(intent) => {
                        info!(
                            "意图识别结果: target={}, confidence={}, intent={}",
                            intent.target, intent.confidence, intent.intent
                        );
                        Some(intent)
                    }
                    Err(e) => {
                        warn!("意图识别 JSON 解析失败: {} (原始内容: {})", e, content);
                        None
                    }
                }
            }
            Err(e) => {
                warn!("意图识别调用失败: {}", e);
                None
            }
        }
    }

    /// 判断是否应切换到 Expert 模式
    pub fn should_switch_to_expert(intent: &IntentResult) -> bool {
        intent.target.eq_ignore_ascii_case("expert") && intent.confidence >= 0.6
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

    /// 创建测试用的 ChatEngine（最小配置）
    fn create_test_engine() -> ChatEngine {
        let config = AppConfig::default();
        ChatEngine::from_config(&config, "你是一个测试助手。".to_string())
    }

    #[test]
    fn test_engine_creation() {
        let engine = create_test_engine();
        assert_eq!(engine.model_name(), "Qwen/Qwen2.5-VL-3B-Instruct");
        assert_eq!(engine.provider_name(), "openai-compat");
    }

    #[test]
    fn test_should_switch_to_expert() {
        let intent = IntentResult {
            target: "expert".to_string(),
            confidence: 0.8,
            intent: "用户想编写 Rust 代码".to_string(),
        };
        assert!(ChatEngine::should_switch_to_expert(&intent));
    }

    #[test]
    fn test_should_not_switch_low_confidence() {
        let intent = IntentResult {
            target: "expert".to_string(),
            confidence: 0.3,
            intent: "用户询问系统使用".to_string(),
        };
        assert!(!ChatEngine::should_switch_to_expert(&intent));
    }

    #[test]
    fn test_should_not_switch_chat() {
        let intent = IntentResult {
            target: "chat".to_string(),
            confidence: 0.9,
            intent: "用户打招呼".to_string(),
        };
        assert!(!ChatEngine::should_switch_to_expert(&intent));
    }

    #[test]
    fn test_intent_response_deserialize() {
        let json = r#"{"target": "expert", "confidence": 0.85, "intent": "用户想写 SQL 查询"}"#;
        let intent: IntentResult = serde_json::from_str(json).unwrap();
        assert_eq!(intent.target, "expert");
        assert!((intent.confidence - 0.85).abs() < f32::EPSILON);
    }
}
