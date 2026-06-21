//! # Chat 模式智能体
//!
//! 对话引导模式，负责：
//! - 用户问答与系统教学
//! - 加载 system.md/user.md 知识库上下文
//! - 生成 UI 控制指令（播放视频、高亮按钮、指引动画）
//! - 简单意图识别与路由
//!
//! # 业务逻辑说明
//!
//! 处理流程：
//! 1. 构建系统提示词（知识库上下文 + 技能列表 + 会话历史 + UI 动作）
//! 2. 生成完整的 Prompt 模板
//! 3. 通过 Rig Agent 调用 LLM 生成回复（LLM 可用时）
//! 4. LLM 不可用时降级为模板引擎，利用所有已收集数据生成有意义的回复
//! 5. 检测是否需要 UI 引导操作
//!
//! Rig 集成说明：
//! - `rig = "0.39"` 已在 Cargo.toml 中声明
//! - 当 LLM 服务（Ollama/OpenAI）可用时，Rig Agent 自动接管回复生成
//! - LLM 不可用时，使用 PromptTemplate 降级生成回复
//! - 通过 `AgentBuilder` 构造 Rig Agent，注入工具和系统提示词

use tracing::{info, warn};

use super::{AgentContext, AgentMode, AgentResponse, UiAction};

/// Chat 模式智能体
///
/// 使用轻量级模型（如 qwen2.5:0.5b）进行意图识别和对话引导。
pub struct ChatAgent {
    /// Agent 上下文环境
    context: AgentContext,
}

impl ChatAgent {
    /// 创建新的 Chat 模式智能体
    pub fn new(context: AgentContext) -> Self {
        Self { context }
    }

    /// 处理用户消息并返回响应
    ///
    /// # 参数
    /// * `tenant_id` — 租户 ID
    /// * `session_id` — 会话 ID
    /// * `message` — 用户消息内容
    ///
    /// # 处理流程
    ///
    /// 1. 构建系统提示上下文（知识库 + 技能 + 历史 + 配置）
    /// 2. 获取会话历史（最近 10 条）
    /// 3. 匹配技能（根据用户输入中的触发词）
    /// 4. 构建完整 Prompt 并尝试通过 Rig Agent 生成回复
    /// 5. Rig Agent 不可用时降级为 PromptTemplate 模板引擎
    /// 6. 检测 UI 引导操作需求
    /// 7. 记录响应到会话
    pub async fn process_message(
        &self,
        tenant_id: &str,
        session_id: &str,
        message: &str,
    ) -> AgentResponse {
        info!(
            "Chat 模式处理消息: 租户={}, 会话={}, 内容={}",
            tenant_id, session_id, message
        );

        // ================================================================
        // 步骤 1: 构建系统提示上下文
        // ================================================================
        let system_context = self.build_system_context();

        // ================================================================
        // 步骤 2: 获取会话历史
        // ================================================================
        let session = self
            .context
            .tenant_manager
            .get_session(tenant_id, session_id)
            .await;
        let history = match &session {
            Some(s) => s.recent_messages(10).to_vec(),
            None => Vec::new(),
        };

        // ================================================================
        // 步骤 3: 匹配技能
        // ================================================================
        let matched_skills = self.context.skill_registry.match_skills(message);
        let _matched_skill_names: Vec<&str> =
            matched_skills.iter().map(|s| s.display_name.as_str()).collect();

        // ================================================================
        // 步骤 4: 检测是否需要 UI 引导操作
        // ================================================================
        let ui_actions = self.detect_ui_actions(message);

        // ================================================================
        // 步骤 5: 构建完整 Prompt 并生成回复
        // ================================================================
        let response_content = self
            .generate_response(&system_context, &history, &matched_skills, message)
            .await;

        info!(
            "Chat 模式响应完成: 租户={}, 会话={}, 回复长度={}",
            tenant_id,
            session_id,
            response_content.len()
        );

        AgentResponse {
            content: response_content,
            mode: AgentMode::Chat,
            has_ui_actions: !ui_actions.is_empty(),
            ui_actions,
            session_id: Some(session_id.to_string()),
        }
    }

    /// 生成回复
    ///
    /// 通过以下步骤生成回复：
    /// 1. 使用历史消息构建对话上下文
    /// 2. 注入知识库内容作为系统知识
    /// 3. 注入匹配技能信息
    /// 4. 尝试通过 Rig Agent 调用 LLM 生成回复
    /// 5. LLM 不可用时降级为 PromptTemplate 模板引擎
    ///
    /// PromptTemplate 降级策略：
    /// - 问候/帮助类：返回友好的引导回复 + 技能建议
    /// - 知识查询类：返回知识库中找到的相关内容摘要
    /// - 功能咨询类：返回匹配的技能信息 + 使用方式
    /// - 其他：返回综合性的引导回复
    async fn generate_response(
        &self,
        system_context: &str,
        history: &[crate::memory::tenant::Message],
        matched_skills: &[&crate::skills::SkillDef],
        message: &str,
    ) -> String {
        // ----------------------------------------------------------------
        // 1. 尝试通过 Rig Agent 调用 LLM 生成回复
        // ----------------------------------------------------------------
        #[cfg(feature = "llm")]
        {
            let llm_result = self
                .try_llm_response(system_context, history, matched_skills, message)
                .await;
            if let Some(response) = llm_result {
                return response;
            }
        }

        // ----------------------------------------------------------------
        // 2. LLM 不可用时，使用 PromptTemplate 降级生成回复
        // ----------------------------------------------------------------
        self.fallback_template_response(system_context, history, matched_skills, message)
    }

    /// 尝试通过 LLM 引擎生成回复
    ///
    /// 从配置中读取 chat_model 配置（api_base, api_key, model_name, temperature, max_tokens），
    /// 构造 ChatEngine，将系统上下文 + 会话历史 + 技能信息打包后调用 LLM。
    ///
    /// # 返回
    /// - `Some(response)` — LLM 调用成功
    /// - `None` — LLM 不可用或调用失败（触发降级）
    async fn try_llm_response(
        &self,
        system_context: &str,
        history: &[crate::memory::tenant::Message],
        matched_skills: &[&crate::skills::SkillDef],
        message: &str,
    ) -> Option<String> {
        use crate::llm::chat::ChatEngine;

        // 从 AppConfig.chat_model 构建 Chat 引擎
        // 自动读取 api_base、api_key、model_name、temperature、max_tokens
        let mut engine = ChatEngine::from_config(
            &self.context.config,
            self.context.i18n.llm_chat_system_prompt().to_string(),
        );

        // 若匹配到技能，将技能信息追加到 system_context 中
        let enriched_context = if !matched_skills.is_empty() {
            let mut ctx = system_context.to_string();
            ctx.push_str("\n\n## 匹配的快捷技能\n\n");
            for skill in matched_skills {
                ctx.push_str(&format!(
                    "- **{}**: {} (命令: `{}`)\n",
                    skill.display_name, skill.description, skill.name
                ));
            }
            ctx
        } else {
            system_context.to_string()
        };

        info!(
            "ChatAgent 调用 LLM: model={}, context_len={}, history_len={}",
            engine.model_name(),
            enriched_context.len(),
            history.len()
        );

        match engine
            .chat_response(&enriched_context, history, message)
            .await
        {
            Ok(response) => {
                info!("ChatAgent LLM 调用成功: 响应长度={}", response.len());
                Some(response)
            }
            Err(e) => {
                warn!("ChatAgent LLM 调用失败，降级到模板引擎: {}", e);
                None
            }
        }
    }

    /// 降级模板引擎
    ///
    /// 当 LLM 不可用时，利用所有已收集的数据（系统上下文、会话历史、匹配技能）
    /// 通过模板引擎生成有意义的回复。
    ///
    /// # 回复策略
    ///
    /// 根据用户消息的内容特征选择回复模板：
    /// - **问候/打招呼** → 友好问候 + 功能简介 + 技能建议
    /// - **帮助/使用** → 知识库内容摘要 + 操作指引
    /// - **功能查询** → 匹配技能详情 + 使用方式
    /// - **一般对话** → 系统能力介绍 + 引导
    fn fallback_template_response(
        &self,
        system_context: &str,
        history: &[crate::memory::tenant::Message],
        matched_skills: &[&crate::skills::SkillDef],
        message: &str,
    ) -> String {
        let msg_lower = message.to_lowercase();

        // ----------------------------------------------------------------
        // 检测问候/打招呼类
        // ----------------------------------------------------------------
        let greeting_keywords = [
            "你好",
            "您好",
            "hello",
            "hi",
            "hey",
            "早上好",
            "下午好",
            "晚上好",
        ];
        if greeting_keywords.iter().any(|k| msg_lower.contains(k)) {
            return self.build_greeting_response(matched_skills);
        }

        // ----------------------------------------------------------------
        // 检测帮助/使用咨询类
        // ----------------------------------------------------------------
        let help_keywords = [
            "怎么",
            "如何",
            "怎样",
            "步骤",
            "教程",
            "guide",
            "how to",
            "help",
            "帮助",
            "使用",
            "功能",
            "能做什么",
            "can you",
        ];
        if help_keywords.iter().any(|k| msg_lower.contains(k)) {
            return self.build_help_response(matched_skills, message);
        }

        // ----------------------------------------------------------------
        // 检测知识库查询类
        // ----------------------------------------------------------------
        if !self.context.knowledge.is_empty() {
            let knowledge_results = self.context.knowledge.search(message);
            if !knowledge_results.is_empty() {
                return self.build_knowledge_response(&knowledge_results, matched_skills);
            }
        }

        // ----------------------------------------------------------------
        // 有匹配技能时 → 技能引导回复
        // ----------------------------------------------------------------
        if !matched_skills.is_empty() {
            return self.build_skill_response(matched_skills, message);
        }

        // ----------------------------------------------------------------
        // 有历史对话时 → 根据上下文回复
        // ----------------------------------------------------------------
        if !history.is_empty() {
            return self.build_context_response(history, message);
        }

        // ----------------------------------------------------------------
        // 默认回复：系统能力介绍
        // ----------------------------------------------------------------
        self.build_default_response(system_context)
    }

    /// 构建问候回复
    fn build_greeting_response(&self, matched_skills: &[&crate::skills::SkillDef]) -> String {
        let mut response = String::new();
        let i18n = &self.context.i18n;

        response.push_str(i18n.chat_greeting_title());
        response.push_str("\n\n");
        response.push_str(i18n.chat_greeting_intro());
        response.push('\n');
        response.push_str(i18n.chat_greeting_item1());
        response.push('\n');
        response.push_str(i18n.chat_greeting_item2());
        response.push('\n');
        response.push_str(i18n.chat_greeting_item3());
        response.push_str("\n\n");

        if !matched_skills.is_empty() {
            response.push_str(i18n.chat_greeting_skills_detected());
            response.push('\n');
            for skill in matched_skills {
                let fav_mark = if skill.is_favorite { i18n.chat_fav_mark() } else { "" };
                response.push_str(&format!("- **{}**{} — {}\n", skill.name, fav_mark, skill.description));
            }
            response.push_str("\n");
        }

        response.push_str(i18n.chat_greeting_footer());
        response
    }

    /// 构建帮助/使用指引回复
    fn build_help_response(
        &self,
        matched_skills: &[&crate::skills::SkillDef],
        message: &str,
    ) -> String {
        let mut response = String::new();
        let i18n = &self.context.i18n;
        response.push_str(i18n.chat_help_title());
        response.push_str("\n\n");

        // 搜索知识库是否有相关内容
        let knowledge_results = self.context.knowledge.search(message);
        if !knowledge_results.is_empty() {
            response.push_str(i18n.chat_help_kb_found());
            response.push_str("\n\n");
            for entry in knowledge_results.iter().take(3) {
                let preview: String = entry
                    .content
                    .chars()
                    .take(200)
                    .collect();
                let preview = if entry.content.chars().count() > 200 {
                    format!("{}...", preview.trim())
                } else {
                    preview
                };
                response.push_str(&format!("**{}**:\n{}\n\n", entry.name, preview));
            }
        }

        response.push_str(i18n.chat_help_cmd_table_title());
        response.push_str("\n\n");
        response.push_str(i18n.chat_help_cmd_table_header());
        response.push('\n');
        response.push_str(i18n.chat_help_cmd_chat());
        response.push('\n');
        response.push_str(i18n.chat_help_cmd_expert());
        response.push('\n');
        response.push_str(i18n.chat_help_cmd_help());
        response.push('\n');
        response.push_str(i18n.chat_help_cmd_exit());
        response.push_str("\n\n");

        if !matched_skills.is_empty() {
            response.push_str(i18n.chat_help_matched_skills());
            response.push_str("\n\n");
            for skill in matched_skills {
                response.push_str(&format!(
                    "- **{}** — {}\n",
                    skill.name, skill.description
                ));
            }
            response.push_str(&format!("\n{}\n", i18n.chat_help_skill_hint()));
        }

        response
    }

    /// 构建知识库回复
    fn build_knowledge_response(
        &self,
        knowledge_results: &[&crate::knowledge::KnowledgeEntry],
        matched_skills: &[&crate::skills::SkillDef],
    ) -> String {
        let mut response = String::new();
        let i18n = &self.context.i18n;
        response.push_str(i18n.chat_kb_response_header());
        response.push_str("\n\n");

        for entry in knowledge_results.iter().take(5) {
            let preview: String = entry.content.chars().take(300).collect();
            let preview = if entry.content.chars().count() > 300 {
                format!("{}...", preview.trim())
            } else {
                preview
            };
            response.push_str(&format!("**{}**\n{}\n\n", entry.name, preview));
        }

        if knowledge_results.len() > 5 {
            response.push_str(&i18n.chat_kb_more_results(knowledge_results.len() - 5));
        }

        if !matched_skills.is_empty() {
            response.push_str(i18n.chat_kb_related_skills());
            response.push('\n');
            for skill in matched_skills {
                response.push_str(&format!("- **{}**: {}\n", skill.name, skill.description));
            }
        }

        response.push_str(i18n.chat_kb_footer());
        response
    }

    /// 构建技能引导回复
    fn build_skill_response(
        &self,
        matched_skills: &[&crate::skills::SkillDef],
        _message: &str,
    ) -> String {
        let mut response = String::new();
        let i18n = &self.context.i18n;
        response.push_str(i18n.chat_skill_header());
        response.push_str("\n\n");

        for skill in matched_skills {
            let fav_mark = if skill.is_favorite { i18n.chat_skill_fav_label() } else { "" };
            response.push_str(&format!(
                "### {} {}\n",
                skill.display_name, fav_mark
            ));
            response.push_str(&format!("{}\n", skill.description));
            if let Some(script) = &skill.script {
                response.push_str(&i18n.chat_skill_script_label().replacen("{}", script, 1));
                response.push('\n');
            }
            response.push_str("\n");
        }

        if matched_skills.len() == 1 {
            response.push_str(&i18n.chat_skill_single_hint(&matched_skills[0].name));
            response.push('\n');
        } else {
            response.push_str(i18n.chat_skill_multi_hint());
            response.push('\n');
        }

        response
    }

    /// 构建基于上下文的回复
    fn build_context_response(
        &self,
        history: &[crate::memory::tenant::Message],
        message: &str,
    ) -> String {
        let mut response = String::new();
        let i18n = &self.context.i18n;

        // 获取最近一条历史消息用于上下文
        if let Some(last_msg) = history.last() {
            if last_msg.role == "assistant" {
                // 如果最后一条是助手的回复，说明是追问
                response.push_str(i18n.chat_context_followup());
                response.push_str("\n\n");
            }
        }

        response.push_str(&i18n.chat_context_received(message));
        response.push_str(i18n.chat_context_options_header());
        response.push('\n');
        response.push_str(i18n.chat_context_help_opt());
        response.push('\n');
        response.push_str(i18n.chat_context_expert_opt());
        response.push('\n');
        response.push_str(i18n.chat_context_skill_opt());
        response.push('\n');

        response
    }

    /// 构建默认回复
    fn build_default_response(&self, system_context: &str) -> String {
        let mut response = String::new();
        let i18n = &self.context.i18n;
        response.push_str(i18n.chat_default_title());
        response.push_str("\n\n");
        response.push_str(i18n.chat_default_intro());
        response.push_str("\n\n");
        response.push_str(i18n.chat_default_chat_title());
        response.push('\n');
        response.push_str(i18n.chat_default_chat_1());
        response.push('\n');
        response.push_str(i18n.chat_default_chat_2());
        response.push('\n');
        response.push_str(i18n.chat_default_chat_3());
        response.push_str("\n\n");
        response.push_str(i18n.chat_default_expert_title());
        response.push('\n');
        response.push_str(i18n.chat_default_expert_1());
        response.push('\n');
        response.push_str(i18n.chat_default_expert_2());
        response.push('\n');
        response.push_str(i18n.chat_default_expert_3());
        response.push_str("\n\n");

        // 添加系统知识库摘要
        if !self.context.knowledge.is_empty() {
            let kbs = self.context.knowledge.list_names();
            response.push_str(&i18n.chat_default_kb_loaded(kbs.len()));
            response.push('\n');
        }

        // 添加可用快捷命令
        let commands = self.context.skill_registry.list_commands();
        if !commands.is_empty() {
            response.push_str(&i18n.chat_default_skills_available(commands.len()));
            response.push('\n');
        }

        response.push_str(i18n.chat_default_footer());
        let _ = system_context;
        response
    }

    /// 获取所有知识库条目
    ///
    /// 返回当前加载的所有知识库条目，供 API 和 UI 使用。
    pub async fn all_knowledge_entries(&self) -> Vec<crate::knowledge::KnowledgeEntry> {
        self.context.knowledge.all_entries()
    }

    /// 构建系统提示上下文
    ///
    /// 将知识库内容格式化为系统提示词，注入到 LLM 上下文中。
    /// 包含：
    /// - 系统角色定义
    /// - 知识库内容
    /// - 可用技能列表
    /// - 系统配置信息
    pub fn build_system_context(&self) -> String {
        let mut context = String::new();
        let i18n = &self.context.i18n;

        // 角色定义
        context.push_str(i18n.chat_role_title());
        context.push('\n');
        context.push_str(i18n.chat_role_desc());
        context.push('\n');
        context.push_str(i18n.chat_role_1());
        context.push('\n');
        context.push_str(i18n.chat_role_2());
        context.push('\n');
        context.push_str(i18n.chat_role_3());
        context.push('\n');
        context.push_str(i18n.chat_role_4());
        context.push_str("\n\n");

        // 系统配置信息
        context.push_str(i18n.chat_system_config());
        context.push('\n');
        context.push_str(&i18n.chat_model_label().replacen("{}", &self.context.config.chat_model.model_name, 1));
        context.push('\n');
        context.push_str(&i18n.expert_model_label().replacen("{}", &self.context.config.expert_model.model_name, 1));
        context.push('\n');
        context.push('\n');
        context.push('\n');

        // 加载知识库上下文
        if !self.context.knowledge.is_empty() {
            context.push_str(i18n.kb_section_title());
            context.push_str("\n\n");
            context.push_str(&self.context.knowledge.format_context());
        }

        // 加载可用技能列表
        let all_skills = self.context.skill_registry.all_skills();
        if !all_skills.is_empty() {
            context.push_str(i18n.skills_section_title());
            context.push_str("\n\n");
            for skill in all_skills {
                let fav_mark = if skill.is_favorite { i18n.chat_skill_fav_label() } else { "" };
                context.push_str(&format!(
                    "- **{}**{}: {} — `{}`\n",
                    skill.display_name, fav_mark, skill.description, skill.name
                ));
            }
            context.push_str("\n");
        }

        // 输出格式指令
        context.push_str(i18n.output_format_title());
        context.push_str("\n\n");
        context.push_str(i18n.output_markdown());
        context.push('\n');
        context.push_str(i18n.output_ordered_list());
        context.push('\n');
        context.push_str(i18n.output_code_block());
        context.push('\n');
        context.push_str(i18n.output_ui_json());
        context.push_str("\n");
        context.push_str("  ```json\n");
        context.push_str("  {\"action\": \"PLAY_VIDEO\", \"payload\": {\"video_id\": \"...\"}}\n");
        context.push_str("  ```\n\n");

        context
    }

    /// 检测是否需要 UI 引导操作
    ///
    /// 根据用户消息内容判断是否需要生成 UI 控制指令。
    /// 支持的 UI 动作类型：
    /// - `SHOW_GUIDE` — 显示步骤指引
    /// - `PLAY_VIDEO` — 播放引导视频
    /// - `HIGHLIGHT_ELEMENT` — 高亮界面元素
    fn detect_ui_actions(&self, message: &str) -> Vec<UiAction> {
        let mut actions = Vec::new();
        let msg_lower = message.to_lowercase();

        // 检测引导请求关键词 -> SHOW_GUIDE
        let guide_keywords = [
            "怎么", "如何", "怎样", "步骤", "教程",
            "guide", "how to", "指引", "引导", "操作流程",
            "walkthrough", "tutorial",
        ];
        if guide_keywords.iter().any(|k| msg_lower.contains(k)) {
            actions.push(UiAction::show_guide(
                1,
                self.context.i18n.ui_guide_content(),
            ));
        }

        // 检测视频播放请求 -> PLAY_VIDEO
        let video_keywords = [
            "视频",
            "演示",
            "demo",
            "video",
            "播放",
            "展示",
            "show me",
        ];
        if video_keywords.iter().any(|k| msg_lower.contains(k)) {
            actions.push(UiAction::play_video("guide_general"));
        }

        // 检测界面元素相关 -> HIGHLIGHT_ELEMENT
        let highlight_keywords = ["按钮", "button", "菜单", "menu", "在哪里", "where is"];
        if highlight_keywords.iter().any(|k| msg_lower.contains(k)) {
            actions.push(UiAction::highlight_element("[data-guide-target]"));
        }

        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::tenant::Message;

    /// 创建一个测试用的 ChatAgent（最小化依赖）
    fn create_test_agent() -> ChatAgent {
        use crate::config::AppConfig;
        use crate::knowledge::KnowledgeBase;
        use crate::memory::tenant::TenantSessionManager;
        use crate::skills::SkillRegistry;
        use assets_i8n::{I18n, Language};
        use std::path::PathBuf;
        use std::sync::Arc;

        let config = AppConfig::default();
        let knowledge = KnowledgeBase::new();
        let tenant_manager = Arc::new(TenantSessionManager::new(PathBuf::from("/tmp/test-tenant")));
        let skill_registry = SkillRegistry::new();

        let context = AgentContext::new(config, knowledge, tenant_manager, skill_registry, I18n::new(Language::ZhCn));
        ChatAgent::new(context)
    }

    #[tokio::test]
    async fn test_greeting_response() {
        let agent = create_test_agent();
        let response = agent.fallback_template_response(
            "test system context",
            &[],
            &[],
            "你好",
        );
        assert!(response.contains("Small Agent"));
        assert!(response.contains("系统教学"));
        assert!(response.contains("编程扩展"));
    }

    #[tokio::test]
    async fn test_help_response() {
        let agent = create_test_agent();
        let response = agent.fallback_template_response(
            "",
            &[],
            &[],
            "怎么使用这个系统",
        );
        assert!(response.contains("使用帮助"));
        assert!(response.contains("/help"));
    }

    #[test]
    fn test_detect_ui_actions_guide() {
        let agent = create_test_agent();
        let actions = agent.detect_ui_actions("怎么导出数据");
        assert!(!actions.is_empty());
        assert!(actions.iter().any(|a| a.action == "SHOW_GUIDE"));
    }

    #[test]
    fn test_detect_ui_actions_video() {
        let agent = create_test_agent();
        let actions = agent.detect_ui_actions("播放演示视频");
        assert!(!actions.is_empty());
        assert!(actions.iter().any(|a| a.action == "PLAY_VIDEO"));
    }

    #[test]
    fn test_build_system_context_contains_knowledge() {
        let agent = create_test_agent();
        let context = agent.build_system_context();
        assert!(context.contains("系统提示词"));
        assert!(context.contains("Chat 对话模式"));
        assert!(context.contains("输出格式"));
    }

    #[tokio::test]
    async fn test_default_response() {
        let agent = create_test_agent();
        let response = agent.fallback_template_response(
            "default context",
            &[],
            &[],
            "随便说点什么",
        );
        assert!(response.contains("Small Agent"));
    }

    #[tokio::test]
    async fn test_build_context_response() {
        let agent = create_test_agent();
        let history = vec![Message::assistant("你好！有什么可以帮助你的？")];
        let response = agent.build_context_response(&history, "我想知道更多");
        assert!(response.contains("我想知道更多"));
        assert!(response.contains("补充说明"));
    }

    #[tokio::test]
    async fn test_greeting_keywords() {
        let agent = create_test_agent();
        let greetings = vec!["您好", "hello", "hi", "早上好"];
        for greeting in greetings {
            let response = agent.fallback_template_response(
                "",
                &[],
                &[],
                greeting,
            );
            assert!(
                response.contains("您好"),
                "问候 '{}' 应该返回问候响应",
                greeting
            );
        }
    }

    #[tokio::test]
    async fn test_help_multiple_keywords() {
        let agent = create_test_agent();
        let queries = vec!["如何使用这个功能", "帮助我", "能做什么"];
        for query in queries {
            let response = agent.fallback_template_response(
                "",
                &[],
                &[],
                query,
            );
            assert!(
                response.contains("使用帮助"),
                "查询 '{}' 应该返回帮助响应",
                query
            );
        }
    }
}
