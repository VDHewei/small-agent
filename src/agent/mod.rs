//! # Agent 智能体驱动层
//!
//! 核心智能体模块，提供两种运行模式：
//! - Chat 模式：用户对话引导、教学、生成界面指令
//! - Expert 模式：系统编程扩展、API 调用、代码生成
//!
//! 基于 Rig 框架构建，统一管理工具流、提示词和会话状态。

pub mod chat;
pub mod expert;

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::config::AppConfig;
use crate::knowledge::KnowledgeBase;
use crate::memory::tenant::TenantSessionManager;
use crate::skills::SkillRegistry;
use assets_i8n::I18n;

/// Agent 运行模式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentMode {
    /// 对话引导模式 — 教学、问答、生成 UI 指令
    Chat,
    /// 专家模式 — 代码生成、API 调用、系统编程
    Expert,
}

impl AgentMode {
    /// 从字符串解析模式
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "expert" | "专家" => AgentMode::Expert,
            _ => AgentMode::Chat,
        }
    }

    /// 返回模式的显示名称（使用 i18n）
    pub fn display_name<'a>(i18n: &'a I18n, mode: &AgentMode) -> &'a str {
        match mode {
            AgentMode::Chat => i18n.mode_chat(),
            AgentMode::Expert => i18n.mode_expert(),
        }
    }
}

/// Agent 响应结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentResponse {
    /// 响应内容（文本）
    pub content: String,
    /// 运行模式
    pub mode: AgentMode,
    /// 是否包含 UI 控制指令
    pub has_ui_actions: bool,
    /// UI 控制指令列表（如播放视频、高亮按钮等）
    pub ui_actions: Vec<UiAction>,
    /// 关联的会话 ID
    pub session_id: Option<String>,
}

/// UI 控制指令
///
/// Chat 模式下的 Agent 可以通过此结构向前端发送界面控制命令，
/// 如播放引导视频、高亮指定按钮、生成指引动画等。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiAction {
    /// 动作类型
    pub action: String,
    /// 动作参数
    pub payload: serde_json::Value,
}

impl UiAction {
    /// 创建播放视频指令
    pub fn play_video(video_id: impl Into<String>) -> Self {
        Self {
            action: "PLAY_VIDEO".to_string(),
            payload: serde_json::json!({"video_id": video_id.into()}),
        }
    }

    /// 创建高亮元素指令
    pub fn highlight_element(selector: impl Into<String>) -> Self {
        Self {
            action: "HIGHLIGHT_ELEMENT".to_string(),
            payload: serde_json::json!({"selector": selector.into()}),
        }
    }

    /// 创建显示步骤指引指令
    pub fn show_guide(step: u32, content: impl Into<String>) -> Self {
        Self {
            action: "SHOW_GUIDE".to_string(),
            payload: serde_json::json!({"step": step, "content": content.into()}),
        }
    }
}

/// Agent 上下文环境
///
/// 包含 Agent 运行所需的所有共享状态。
pub struct AgentContext {
    /// 系统配置
    pub config: AppConfig,
    /// 知识库
    pub knowledge: KnowledgeBase,
    /// 租户会话管理器
    pub tenant_manager: Arc<TenantSessionManager>,
    /// 技能注册表
    pub skill_registry: SkillRegistry,
    /// 国际化
    pub i18n: I18n,
}

impl AgentContext {
    /// 创建新的 Agent 上下文
    pub fn new(
        config: AppConfig,
        knowledge: KnowledgeBase,
        tenant_manager: Arc<TenantSessionManager>,
        skill_registry: SkillRegistry,
        i18n: I18n,
    ) -> Self {
        Self {
            config,
            knowledge,
            tenant_manager,
            skill_registry,
            i18n,
        }
    }

    /// 克隆 Agent 上下文（创建共享引用的副本）
    ///
    /// 用于同时创建 Chat 和 Expert 两个 Agent，
    /// 它们共享同一个租户管理器（Arc），但拥有独立的知识库和技能注册表副本。
    pub fn clone_agent_context(&self) -> Self {
        Self {
            config: self.config.clone(),
            knowledge: self.knowledge.clone(),
            tenant_manager: self.tenant_manager.clone(),
            skill_registry: self.skill_registry.clone(),
            i18n: I18n::new(self.i18n.language),
        }
    }
}
