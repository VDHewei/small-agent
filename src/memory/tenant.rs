//! # 多租户会话与记忆管理 (Tenant Session & Memory Management)
//!
//! 核心功能：
//! 1. 租户隔离 — 每个租户拥有独立的会话历史
//! 2. 会话管理 — 记录、查询、清理用户会话
//! 3. 记忆蒸馏 — 从历史会话中提取用户习惯，沉淀为 Skill
//! 4. 记忆持久化 — 将会话和技能存储到文件系统

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::fs;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use uuid::Uuid;

/// 用户会话消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    /// 消息唯一标识
    pub id: String,
    /// 角色：user / assistant / system
    pub role: String,
    /// 消息内容
    pub content: String,
    /// 消息时间戳
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// 关联的元数据（如调用的工具名、执行的脚本等）
    pub metadata: Option<serde_json::Value>,
}

impl Message {
    /// 创建新的用户消息
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            role: "user".to_string(),
            content: content.into(),
            timestamp: chrono::Utc::now(),
            metadata: None,
        }
    }

    /// 创建新的助手消息
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            role: "assistant".to_string(),
            content: content.into(),
            timestamp: chrono::Utc::now(),
            metadata: None,
        }
    }

    /// 创建新的系统消息
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            role: "system".to_string(),
            content: content.into(),
            timestamp: chrono::Utc::now(),
            metadata: None,
        }
    }
}

/// 用户会话 (Session)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// 会话唯一标识
    pub id: String,
    /// 租户 ID
    pub tenant_id: String,
    /// 用户标识
    pub user_id: String,
    /// 会话消息列表
    pub messages: Vec<Message>,
    /// 会话创建时间
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// 最后活跃时间
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// 是否活跃
    pub active: bool,
    /// 会话摘要（用于快速回顾）
    pub summary: Option<String>,
}

impl Session {
    /// 创建新会话
    pub fn new(tenant_id: String, user_id: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            tenant_id,
            user_id,
            messages: Vec::new(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            active: true,
            summary: None,
        }
    }

    /// 添加消息到会话
    pub fn add_message(&mut self, message: Message) {
        self.messages.push(message);
        self.updated_at = chrono::Utc::now();
    }

    /// 获取会话中指定数量的最近消息
    pub fn recent_messages(&self, count: usize) -> &[Message] {
        let start = self.messages.len().saturating_sub(count);
        &self.messages[start..]
    }

    /// 清理过旧消息，保留最近 N 条
    pub fn trim(&mut self, keep: usize) {
        if self.messages.len() > keep {
            let drain_count = self.messages.len() - keep;
            self.messages.drain(..drain_count);
        }
    }
}

/// 用户技能 (Skill) — 从用户习惯中提取或用户自定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSkill {
    /// 技能唯一标识
    pub id: String,
    /// 技能名称 / 命令标志，例如 "/export_pg_schema"
    pub name: String,
    /// 技能描述（供 LLM 匹配使用场景）
    pub description: String,
    /// 关联的脚本路径（沙箱执行）
    pub script_path: Option<String>,
    /// 关联的脚本内容（内联脚本）
    pub script_content: Option<String>,
    /// 脚本语言类型：lua / python / javascript
    pub script_lang: Option<String>,
    /// 是否标记为常用（在输入 / 时优先提示）
    pub is_favorite: bool,
    /// 使用次数统计
    pub usage_count: u64,
    /// 创建时间
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// 最后使用时间
    pub last_used_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl UserSkill {
    /// 创建新技能
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            description: description.into(),
            script_path: None,
            script_content: None,
            script_lang: None,
            is_favorite: false,
            usage_count: 0,
            created_at: chrono::Utc::now(),
            last_used_at: None,
        }
    }

    /// 记录一次使用
    pub fn record_usage(&mut self) {
        self.usage_count += 1;
        self.last_used_at = Some(chrono::Utc::now());
    }
}

/// 租户会话管理器 (Tenant Session Manager)
///
/// 管理所有租户的会话和技能数据，提供线程安全的并发访问。
pub struct TenantSessionManager {
    /// 存储根目录（每个租户在其下拥有独立子目录）
    data_dir: PathBuf,
    /// 租户 ID -> 会话列表
    sessions: Arc<RwLock<HashMap<String, Vec<Session>>>>,
    /// 租户 ID -> 技能列表
    tenant_skills: Arc<RwLock<HashMap<String, Vec<UserSkill>>>>,
}

impl TenantSessionManager {
    /// 创建新的租户会话管理器
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            tenant_skills: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// 获取或创建租户的新会话
    pub async fn create_session(&self, tenant_id: &str, user_id: &str) -> Session {
        let session = Session::new(tenant_id.to_string(), user_id.to_string());
        let mut sessions = self.sessions.write().await;
        sessions
            .entry(tenant_id.to_string())
            .or_insert_with(Vec::new)
            .push(session.clone());
        info!("为租户 {} 创建新会话 {}", tenant_id, session.id);
        session
    }

    /// 获取租户的所有活跃会话
    pub async fn get_active_sessions(&self, tenant_id: &str) -> Vec<Session> {
        let sessions = self.sessions.read().await;
        sessions
            .get(tenant_id)
            .map(|s| {
                s.iter()
                    .filter(|s| s.active)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 通过会话 ID 获取会话
    pub async fn get_session(&self, tenant_id: &str, session_id: &str) -> Option<Session> {
        let sessions = self.sessions.read().await;
        sessions
            .get(tenant_id)
            .and_then(|s| s.iter().find(|s| s.id == session_id))
            .cloned()
    }

    /// 向会话添加消息
    pub async fn add_message(
        &self,
        tenant_id: &str,
        session_id: &str,
        message: Message,
    ) -> anyhow::Result<()> {
        let mut sessions = self.sessions.write().await;
        let session = sessions
            .get_mut(tenant_id)
            .and_then(|s| s.iter_mut().find(|s| s.id == session_id))
            .ok_or_else(|| anyhow::anyhow!("会话不存在: {}", session_id))?;
        session.add_message(message);
        Ok(())
    }

    /// 关闭会话
    pub async fn close_session(&self, tenant_id: &str, session_id: &str) {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions
            .get_mut(tenant_id)
            .and_then(|s| s.iter_mut().find(|s| s.id == session_id))
        {
            session.active = false;
            session.updated_at = chrono::Utc::now();
        }
    }

    /// 为租户添加技能
    pub async fn add_skill(&self, tenant_id: &str, skill: UserSkill) {
        let mut skills = self.tenant_skills.write().await;
        skills
            .entry(tenant_id.to_string())
            .or_insert_with(Vec::new)
            .push(skill);
    }

    /// 获取租户的所有技能
    pub async fn get_skills(&self, tenant_id: &str) -> Vec<UserSkill> {
        let skills = self.tenant_skills.read().await;
        skills
            .get(tenant_id)
            .cloned()
            .unwrap_or_default()
    }

    /// 获取租户的常用技能（标记为收藏/高频的）
    pub async fn get_favorite_skills(&self, tenant_id: &str) -> Vec<UserSkill> {
        let skills = self.tenant_skills.read().await;
        skills
            .get(tenant_id)
            .map(|s| {
                s.iter()
                    .filter(|s| s.is_favorite)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 记录技能使用
    pub async fn record_skill_usage(&self, tenant_id: &str, skill_name: &str) {
        let mut skills = self.tenant_skills.write().await;
        if let Some(skill) = skills
            .get_mut(tenant_id)
            .and_then(|s| s.iter_mut().find(|s| s.name == skill_name))
        {
            skill.record_usage();
        }
    }

    /// 记忆蒸馏：分析租户历史会话，提取习惯并生成技能
    ///
    /// # 蒸馏算法
    ///
    /// 1. **命令蒸馏** — 统计所有 `/` 开头命令的使用频率，高频命令自动生成为 Skill
    /// 2. **话题蒸馏** — 分析消息中的关键词模式，发现用户的重复性工作主题
    /// 3. **技能生成** — 将高频模式固化为 UserSkill 条目
    /// 4. **常用标记** — 使用超过阈值的技能自动标记为常用（is_favorite）
    /// 5. **增量更新** — 新蒸馏的技能与已有技能合并，避免重复
    ///
    /// # 参数
    /// * `tenant_id` — 要蒸馏的目标租户 ID
    pub async fn distill_memories_to_skills(&self, tenant_id: &str) {
        info!("开始记忆蒸馏: 租户={}", tenant_id);

        // ================================================================
        // 1. 获取租户的所有会话消息
        // ================================================================
        let sessions = self.sessions.read().await;
        let tenant_sessions = match sessions.get(tenant_id) {
            Some(s) => s.clone(),
            None => {
                info!("租户 {} 没有会话数据，跳过蒸馏", tenant_id);
                return;
            }
        };
        drop(sessions); // 尽早释放读锁

        if tenant_sessions.is_empty() {
            info!("租户 {} 会话为空，跳过蒸馏", tenant_id);
            return;
        }

        // ================================================================
        // 2. 收集用户消息并分析
        // ================================================================
        let mut command_counts: HashMap<String, u32> = HashMap::new();
        let mut topic_counts: HashMap<String, u32> = HashMap::new();
        let mut total_messages: u32 = 0;

        // 定义常见编程话题关键词
        let topic_keywords: &[(&str, &str)] = &[
            ("sql", "数据库查询"),
            ("数据库", "数据库操作"),
            ("api", "API 调用"),
            ("接口", "API 集成"),
            ("go", "Go 编程"),
            ("rust", "Rust 编程"),
            ("typescript", "TypeScript 编程"),
            ("javascript", "JavaScript 编程"),
            ("python", "Python 编程"),
            ("lua", "Lua 脚本"),
            ("查询", "数据查询"),
            ("导出", "数据导出"),
            ("导入", "数据导入"),
            ("报表", "报表生成"),
            ("测试", "测试开发"),
            ("部署", "部署运维"),
            ("配置", "配置管理"),
            ("监控", "监控告警"),
        ];

        for session in &tenant_sessions {
            for message in &session.messages {
                if message.role != "user" {
                    continue;
                }
                total_messages += 1;
                let content = message.content.as_str();

                // 检测命令模式（/ 开头）
                if content.starts_with('/') {
                    let cmd = content.split_whitespace().next().unwrap_or(content);
                    *command_counts.entry(cmd.to_string()).or_insert(0) += 1;
                }

                // 检测话题模式
                let content_lower = content.to_lowercase();
                for (keyword, topic) in topic_keywords {
                    if content_lower.contains(keyword) {
                        *topic_counts.entry(topic.to_string()).or_insert(0) += 1;
                    }
                }
            }
        }

        info!(
            "蒸馏分析完成: 租户={}, 总消息数={}, 发现 {} 个命令模式, {} 个话题模式",
            tenant_id,
            total_messages,
            command_counts.len(),
            topic_counts.len()
        );

        // ================================================================
        // 3. 生成新的技能条目
        // ================================================================
        let mut new_skills: Vec<UserSkill> = Vec::new();

        // 命令蒸馏阈值：使用 >= 2 次的命令提炼为技能
        let command_threshold = 2u32;
        for (cmd, count) in &command_counts {
            if *count >= command_threshold {
                let description = format!(
                    "自动蒸馏技能：命令 {} 已使用 {} 次",
                    cmd, count
                );
                let mut skill = UserSkill::new(cmd.clone(), description);
                // 高频使用的命令自动标记为常用
                if *count >= 3 {
                    skill.is_favorite = true;
                }
                skill.usage_count = *count as u64;
                new_skills.push(skill);
            }
        }

        // 话题蒸馏阈值：同一话题出现 >= 3 次生成技能
        let topic_threshold = 3u32;
        for (topic, count) in &topic_counts {
            if *count >= topic_threshold {
                let skill_name = format!("/distill_{}", topic.to_lowercase().replace(' ', "_"));
                let description = format!(
                    "自动蒸馏技能：您经常进行「{}」相关操作（{} 次）",
                    topic, count
                );
                let mut skill = UserSkill::new(skill_name, description);
                skill.usage_count = *count as u64;
                // 高频话题标记为常用
                if *count >= 5 {
                    skill.is_favorite = true;
                }
                new_skills.push(skill);
            }
        }

        if new_skills.is_empty() && command_counts.is_empty() && topic_counts.is_empty() {
            info!(
                "租户 {} 未发现可蒸馏的技能模式（消息数={}），跳过",
                tenant_id, total_messages
            );
            return;
        }

        // ================================================================
        // 4. 合并到现有技能列表
        // ================================================================
        let mut existing_skills = self.tenant_skills.write().await;
        let tenant_skill_list = existing_skills
            .entry(tenant_id.to_string())
            .or_insert_with(Vec::new);

        let mut added_count = 0u32;
        let mut updated_count = 0u32;

        for new_skill in &new_skills {
            // 检查是否已存在同名技能
            let existing = tenant_skill_list
                .iter_mut()
                .find(|s| s.name == new_skill.name);

            match existing {
                Some(existing_skill) => {
                    // 更新：合并使用次数
                    existing_skill.usage_count += new_skill.usage_count;
                    existing_skill.last_used_at = Some(chrono::Utc::now());
                    // 如果蒸馏发现高频使用，提升为常用
                    if new_skill.is_favorite {
                        existing_skill.is_favorite = true;
                    }
                    updated_count += 1;
                }
                None => {
                    // 新增
                    tenant_skill_list.push(new_skill.clone());
                    added_count += 1;
                }
            }
        }

        info!(
            "记忆蒸馏完成: 租户={}, 新增 {} 个技能, 更新 {} 个技能, 当前共 {} 个技能",
            tenant_id,
            added_count,
            updated_count,
            tenant_skill_list.len()
        );

        // ================================================================
        // 5. 持久化蒸馏结果
        // ================================================================
        if added_count > 0 || updated_count > 0 {
            if let Err(e) = self.persist_tenant(tenant_id).await {
                warn!("持久化蒸馏技能失败: {}", e);
            }
        }
    }

    /// 持久化所有会话数据到文件系统
    ///
    /// 每个租户的数据存储在其独立子目录下：
    /// - {data_dir}/{tenant_id}/sessions.json — 会话数据
    /// - {data_dir}/{tenant_id}/skills.json — 技能数据
    pub async fn persist_all(&self) -> anyhow::Result<()> {
        info!("正在持久化所有租户数据到: {:?}", self.data_dir);

        // 确保数据根目录存在
        std::fs::create_dir_all(&self.data_dir)?;

        // 持久化每个租户的数据
        let tenants: Vec<String> = {
            let mut tenant_ids: Vec<String> = Vec::new();
            // 收集所有有会话的租户
            let sessions = self.sessions.read().await;
            for tenant_id in sessions.keys() {
                tenant_ids.push(tenant_id.clone());
            }
            // 收集所有有技能的租户
            let skills = self.tenant_skills.read().await;
            for tenant_id in skills.keys() {
                if !tenant_ids.contains(tenant_id) {
                    tenant_ids.push(tenant_id.clone());
                }
            }
            tenant_ids
        };

        for tenant_id in &tenants {
            self.persist_tenant(tenant_id).await?;
        }

        info!("已持久化 {} 个租户的数据", tenants.len());
        Ok(())
    }

    /// 持久化单个租户的数据
    async fn persist_tenant(&self, tenant_id: &str) -> anyhow::Result<()> {
        let tenant_dir = self.data_dir.join(tenant_id);
        std::fs::create_dir_all(&tenant_dir)?;

        // 持久化会话
        let sessions_path = tenant_dir.join("sessions.json");
        {
            let sessions = self.sessions.read().await;
            if let Some(tenant_sessions) = sessions.get(tenant_id) {
                let json = serde_json::to_string_pretty(tenant_sessions)?;
                std::fs::write(&sessions_path, json)?;
                debug!("已持久化 {} 个会话到 {:?}", tenant_sessions.len(), sessions_path);
            }
        }

        // 持久化技能
        let skills_path = tenant_dir.join("skills.json");
        {
            let skills = self.tenant_skills.read().await;
            if let Some(tenant_skills) = skills.get(tenant_id) {
                let json = serde_json::to_string_pretty(tenant_skills)?;
                std::fs::write(&skills_path, json)?;
                debug!("已持久化 {} 个技能到 {:?}", tenant_skills.len(), skills_path);
            }
        }

        Ok(())
    }

    /// 从文件系统加载所有数据
    pub async fn load_all(&self) -> anyhow::Result<()> {
        info!("正在从文件系统加载租户数据: {:?}", self.data_dir);

        if !self.data_dir.exists() {
            warn!("数据目录不存在: {:?}", self.data_dir);
            return Ok(());
        }

        let mut loaded_count = 0u32;
        let mut entries = fs::read_dir(&self.data_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }

            let tenant_id = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string();

            // 加载会话
            let sessions_path = path.join("sessions.json");
            if sessions_path.exists() {
                let content = fs::read_to_string(&sessions_path).await?;
                let sessions: Vec<Session> = serde_json::from_str(&content)?;
                let mut sessions_map = self.sessions.write().await;
                sessions_map.insert(tenant_id.clone(), sessions);
                debug!("已加载租户 {} 的会话数据", tenant_id);
            }

            // 加载技能
            let skills_path = path.join("skills.json");
            if skills_path.exists() {
                let content = tokio::fs::read_to_string(&skills_path).await?;
                let skills: Vec<UserSkill> = serde_json::from_str(&content)?;
                let mut skills_map = self.tenant_skills.write().await;
                skills_map.insert(tenant_id.clone(), skills);
                debug!("已加载租户 {} 的技能数据", tenant_id);
            }

            loaded_count += 1;
        }

        info!("已从文件系统加载 {} 个租户的数据", loaded_count);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_session() {
        let session = Session::new("tenant1".to_string(), "user1".to_string());
        assert_eq!(session.tenant_id, "tenant1");
        assert_eq!(session.user_id, "user1");
        assert!(session.active);
        assert!(session.messages.is_empty());
    }

    #[test]
    fn test_add_message() {
        let mut session = Session::new("t1".to_string(), "u1".to_string());
        session.add_message(Message::user("你好"));
        session.add_message(Message::assistant("你好！有什么可以帮助你的？"));
        assert_eq!(session.messages.len(), 2);
    }

    #[test]
    fn test_trim_messages() {
        let mut session = Session::new("t1".to_string(), "u1".to_string());
        for i in 0..10 {
            session.add_message(Message::user(format!("消息 {}", i)));
        }
        assert_eq!(session.messages.len(), 10);
        session.trim(5);
        assert_eq!(session.messages.len(), 5);
        assert_eq!(session.messages[0].content, "消息 5");
    }

    #[test]
    fn test_recent_messages() {
        let mut session = Session::new("t1".to_string(), "u1".to_string());
        for i in 0..10 {
            session.add_message(Message::user(format!("msg {}", i)));
        }
        let recent = session.recent_messages(3);
        assert_eq!(recent.len(), 3);
        assert_eq!(recent[0].content, "msg 7");
    }

    #[test]
    fn test_user_skill() {
        let mut skill = UserSkill::new("/export_schema", "导出数据库 Schema");
        skill.is_favorite = true;
        skill.record_usage();
        assert_eq!(skill.usage_count, 1);
        assert!(skill.is_favorite);
    }
}
