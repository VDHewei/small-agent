//! # 统一 Prompt 构建器
//!
//! 负责为 Chat/Expert 双模式构建结构化的 LLM Prompt 模板，
//! 注入系统上下文、知识库内容、会话历史、技能列表和 Swagger 工具。

use crate::knowledge::KnowledgeBase;
use crate::memory::tenant::Message;
use crate::skills::SkillDef;
use crate::config::AppConfig;
// I18n imported via assets_i8n::global_i18n()

/// 统一的 Prompt 构建器
///
/// 提供静态方法，为不同场景生成格式化的 Prompt 字符串。
pub struct PromptBuilder;

impl PromptBuilder {
    /// 构建 Chat 模式完整 Prompt 上下文
    ///
    /// 注入：
    /// - 系统角色定义
    /// - 知识库上下文（system.md/user.md）
    /// - 可用技能列表
    /// - 会话历史（最近 N 条）
    /// - 输出格式约束
    ///
    /// # 返回
    /// 格式化的系统提示词字符串
    pub fn build_chat_context(
        knowledge: &KnowledgeBase,
        config: &AppConfig,
        matched_skills: &[&SkillDef],
        history: &[Message],
    ) -> String {
        let mut context = String::new();
        let i18n = assets_i8n::global_i18n();

        // 角色定义
        context.push_str(i18n.chat_role_desc());
        context.push('\n');
        context.push_str(i18n.chat_role_1());
        context.push('\n');
        context.push_str(i18n.chat_role_2());
        context.push('\n');
        context.push_str(i18n.chat_role_3());
        context.push('\n');
        context.push_str(i18n.chat_role_4());

        // 系统配置信息
        context.push_str("\n\n");
        context.push_str(i18n.chat_system_config());
        context.push('\n');
        context.push_str(&i18n.chat_model_label().replacen("{}", &config.chat_model.model_name, 1));
        context.push('\n');
        context.push_str(&i18n.expert_model_label().replacen("{}", &config.expert_model.model_name, 1));
        context.push('\n');

        // 注入知识库
        if !knowledge.is_empty() {
            context.push('\n');
            context.push_str(i18n.kb_section_title());
            context.push_str("\n\n");
            context.push_str(&knowledge.format_context());
        }

        // 注入技能列表
        if !matched_skills.is_empty() {
            context.push('\n');
            context.push_str(i18n.matched_skills_title());
            context.push_str("\n\n");
            for skill in matched_skills {
                let fav_mark = if skill.is_favorite { i18n.chat_skill_fav_label() } else { "" };
                context.push_str(&format!(
                    "- **{}**{}: {} — `{}`\n",
                    skill.display_name, fav_mark, skill.description, skill.name
                ));
            }
        }

        // 注入会话概要
        if !history.is_empty() {
            context.push('\n');
            context.push_str(&format!("## 会话概要\n\n当前会话共 {} 条消息。\n\n", history.len()));
        }

        // 输出格式约束
        context.push_str(i18n.output_format_title());
        context.push_str("\n\n");
        context.push_str(i18n.output_markdown());
        context.push('\n');
        context.push_str(i18n.output_ordered_list());
        context.push('\n');
        context.push_str(i18n.output_code_block());
        context.push('\n');
        context.push_str("- 如需生成 UI 控制指令，使用 JSON 格式\n");

        context
    }

    /// 构建 Expert 模式完整 Prompt 上下文
    ///
    /// 注入：
    /// - 专家角色定义
    /// - Swagger API 工具上下文
    /// - 沙箱执行能力说明
    /// - 会话历史
    /// - 输出格式约束
    ///
    /// # 返回
    /// 格式化的系统提示词字符串
    pub fn build_expert_context(
        _knowledge: &KnowledgeBase,
        config: &AppConfig,
        swagger_context: Option<&str>,
        history: &[Message],
    ) -> String {
        let mut context = String::new();
        let i18n = assets_i8n::global_i18n();

        // 角色定义
        context.push_str(i18n.expert_role_desc());
        context.push('\n');
        context.push_str(i18n.expert_role_1());
        context.push('\n');
        context.push_str(i18n.expert_role_2());
        context.push('\n');
        context.push_str(i18n.expert_role_3());
        context.push('\n');
        context.push_str(i18n.expert_role_4());

        // 系统配置
        context.push_str("\n\n");
        context.push_str(i18n.config_current_model_title());
        context.push('\n');
        context.push_str(&i18n.config_expert_model().replacen("{}", &config.expert_model.model_name, 1));
        context.push_str("\n\n");

        // 注入 Swagger API 工具
        if let Some(swagger) = swagger_context {
            if !swagger.is_empty() {
                context.push_str("## 可用的 API 工具\n\n");
                context.push_str(swagger);
                context.push('\n');
            }
        }

        // 沙箱能力说明
        context.push_str(i18n.expert_sandbox_title());
        context.push_str("\n\n");
        context.push_str(i18n.expert_sandbox_ready());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_lua());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_python());
        context.push('\n');
        #[cfg(feature = "javascript")]
        {
            context.push_str("- JavaScript 沙箱: rquickjs 引擎，QuickJS (~100% ES2025)\n");
        }
        context.push_str(i18n.expert_sandbox_security_title());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_no_fs());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_no_net());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_timeout());
        context.push_str("\n\n");

        // 会话概要
        if !history.is_empty() {
            context.push_str(&format!("## 会话概要\n\n当前会话共 {} 条消息。\n\n", history.len()));
        }

        // 输出格式
        context.push_str(i18n.output_format_title());
        context.push_str("\n\n");
        context.push_str(i18n.output_markdown());
        context.push('\n');
        context.push_str(i18n.expert_output_lang_block());
        context.push('\n');
        context.push_str(i18n.expert_output_runnable());
        context.push('\n');
        context.push_str(i18n.expert_output_comments());
        context.push('\n');
        context.push_str(i18n.expert_output_build_instructions());
        context.push('\n');

        context
    }

    /// 构建系统角色提示词
    ///
    /// 简短的角色定义，用于 Rig Agent 的 preamble。
    pub fn build_system_role(role: &str, description: &str) -> String {
        format!("{}\n\n{}", role, description)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::knowledge::KnowledgeBase;

    #[test]
    fn test_build_chat_context_basic() {
        let knowledge = KnowledgeBase::new();
        let config = AppConfig::default();
        let context = PromptBuilder::build_chat_context(&knowledge, &config, &[], &[]);
        assert!(context.contains("引导助手"));
        assert!(context.contains("Chat 模型"));
        assert!(context.contains("Expert 模型"));
        assert!(context.contains("输出格式"));
    }

    #[test]
    fn test_build_expert_context_basic() {
        let knowledge = KnowledgeBase::new();
        let config = AppConfig::default();
        let context = PromptBuilder::build_expert_context(&knowledge, &config, None, &[]);
        assert!(context.contains("编程专家"));
        assert!(context.contains("沙箱"));
        assert!(context.contains("Lua"));
        assert!(context.contains("安全限制"));
    }

    #[test]
    fn test_build_expert_context_with_swagger() {
        let knowledge = KnowledgeBase::new();
        let config = AppConfig::default();
        let swagger = "GET /api/users: 获取用户列表\nPOST /api/users: 创建用户";
        let context = PromptBuilder::build_expert_context(
            &knowledge,
            &config,
            Some(swagger),
            &[],
        );
        assert!(context.contains("API 工具"));
        assert!(context.contains("/api/users"));
    }

    #[test]
    fn test_build_system_role() {
        let role = PromptBuilder::build_system_role("你是一个助手。", "帮忙解答问题。");
        assert_eq!(role, "你是一个助手。\n\n帮忙解答问题。");
    }
}
