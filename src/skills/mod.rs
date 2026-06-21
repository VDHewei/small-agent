//! # 技能管理模块 (Skills Management)
//!
//! 管理系统的内置技能和用户自定义技能：
//! - 技能发现：扫描技能目录，加载技能定义
//! - 技能注册：将技能注册到 Agent 的工具列表
//! - 技能匹配：根据用户输入匹配合适的技能
//! - 快捷命令：管理 / 开头的快捷命令
//! - 本地注册服务：通过 LocalSkillRegistry 管理 .skill_registry 目录

pub mod local_registry;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use tracing::{info, warn};

pub use local_registry::LocalSkillRegistry;

/// 技能定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDef {
    /// 技能唯一标识
    pub id: String,
    /// 技能名称 / 命令标志，例如 "/export_pg_schema"
    pub name: String,
    /// 技能显示名称
    pub display_name: String,
    /// 技能描述
    pub description: String,
    /// 技能版本
    pub version: String,
    /// 作者
    pub author: Option<String>,
    /// 关联的脚本路径（相对于 skills 目录）
    pub script: Option<String>,
    /// 脚本语言类型：lua / python / javascript
    pub script_lang: Option<String>,
    /// 触发器：匹配的用户输入关键词
    pub triggers: Vec<String>,
    /// 是否为系统内置技能
    pub is_system: bool,
    /// 是否标记为常用
    pub is_favorite: bool,
    /// 依赖的其他技能 ID 列表
    pub dependencies: Vec<String>,
}

/// 技能注册表
#[derive(Clone)]
pub struct SkillRegistry {
    /// 所有已加载的技能（名称 -> SkillDef）
    skills: HashMap<String, SkillDef>,
    /// 快捷命令索引（命令 -> SkillDef）
    command_index: HashMap<String, String>,
    /// 关键词触发器索引（关键词 -> SkillDef 名称列表）
    trigger_index: HashMap<String, Vec<String>>,
}

impl SkillRegistry {
    /// 创建空的技能注册表
    pub fn new() -> Self {
        Self {
            skills: HashMap::new(),
            command_index: HashMap::new(),
            trigger_index: HashMap::new(),
        }
    }

    /// 从目录加载技能
    ///
    /// # 参数
    /// * `dir` — 技能目录路径，扫描其中的 .json / .yaml / .toml 技能定义文件
    pub fn load_from_dir(dir: &Path) -> anyhow::Result<Self> {
        let mut registry = SkillRegistry::new();

        if !dir.exists() {
            warn!("技能目录不存在: {:?}", dir);
            return Ok(registry);
        }

        // 扫描技能定义文件
        let pattern = dir.join("*.json");
        for entry in glob::glob(&pattern.to_string_lossy())
            .map_err(|e| anyhow::anyhow!("无法扫描技能目录: {}", e))?
        {
            match entry {
                Ok(path) => {
                    match Self::load_skill_file(&path) {
                        Ok(skill) => {
                            let name = skill.name.clone();
                            registry.register(skill);
                            info!("已加载技能: {} ({:?})", name, path);
                        }
                        Err(e) => {
                            warn!("加载技能文件 {:?} 失败: {}", path, e);
                        }
                    }
                }
                Err(e) => {
                    warn!("读取技能目录条目失败: {}", e);
                }
            }
        }

        info!("技能注册表已加载 {} 个技能", registry.skills.len());
        Ok(registry)
    }

    /// 从单个文件加载技能定义
    fn load_skill_file(path: &Path) -> anyhow::Result<SkillDef> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("读取技能文件失败: {}", e))?;

        // 尝试 JSON 格式
        if let Ok(skill) = serde_json::from_str::<SkillDef>(&content) {
            return Ok(skill);
        }

        // 尝试 YAML 格式
        if let Ok(skill) = serde_yaml::from_str::<SkillDef>(&content) {
            return Ok(skill);
        }

        anyhow::bail!("无法解析技能文件（不是有效的 JSON 或 YAML）");
    }

    /// 注册一个技能
    pub fn register(&mut self, skill: SkillDef) {
        let name = skill.name.clone();
        let is_command = name.starts_with('/');

        // 如果是快捷命令，加入命令索引
        if is_command {
            self.command_index.insert(name.clone(), name.clone());
        }

        // 注册触发器关键词
        for trigger in &skill.triggers {
            self.trigger_index
                .entry(trigger.to_lowercase())
                .or_insert_with(Vec::new)
                .push(name.clone());
        }

        self.skills.insert(name, skill);
    }

    /// 注销一个技能
    pub fn unregister(&mut self, name: &str) {
        if let Some(skill) = self.skills.remove(name) {
            self.command_index.remove(name);
            for trigger in &skill.triggers {
                if let Some(entries) = self.trigger_index.get_mut(&trigger.to_lowercase()) {
                    entries.retain(|n| n != name);
                }
            }
        }
    }

    /// 通过名称获取技能
    pub fn get(&self, name: &str) -> Option<&SkillDef> {
        self.skills.get(name)
    }

    /// 通过快捷命令获取技能（如 "/export"）
    pub fn get_by_command(&self, command: &str) -> Option<&SkillDef> {
        self.command_index
            .get(command)
            .and_then(|name| self.skills.get(name))
    }

    /// 通过用户输入匹配技能（优先精确匹配，然后触发词匹配）
    pub fn match_skills(&self, input: &str) -> Vec<&SkillDef> {
        let lower = input.to_lowercase();

        // 查找匹配触发词的技能
        let mut matched: Vec<&SkillDef> = self
            .trigger_index
            .iter()
            .filter(|(trigger, _)| lower.contains(trigger.as_str()))
            .flat_map(|(_, names)| names.iter())
            .filter_map(|name| self.skills.get(name))
            .collect();

        // 去重
        matched.sort_by_key(|s| s.name.as_str());
        matched.dedup_by_key(|s| s.name.as_str());

        matched
    }

    /// 获取所有可用的快捷命令列表
    pub fn list_commands(&self) -> Vec<&SkillDef> {
        self.command_index
            .keys()
            .filter_map(|name| self.skills.get(name))
            .collect()
    }

    /// 获取所有常用（收藏）技能
    pub fn list_favorites(&self) -> Vec<&SkillDef> {
        self.skills
            .values()
            .filter(|s| s.is_favorite)
            .collect()
    }

    /// 获取所有系统内置技能
    pub fn list_system_skills(&self) -> Vec<&SkillDef> {
        self.skills
            .values()
            .filter(|s| s.is_system)
            .collect()
    }

    /// 获取所有技能
    pub fn all_skills(&self) -> Vec<&SkillDef> {
        self.skills.values().collect()
    }

    /// 技能总数
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// 从本地技能注册表（local_skill_registry）同步所有技能到本注册表
    ///
    /// 这是连接 `LocalSkillRegistry` 文件存储与运行时 `SkillRegistry` 的核心桥梁。
    /// 启动时调用一次即可将 `.skill_registry` 中所有技能加载到内存。
    ///
    /// # 示例
    ///
    /// ```rust,ignore
    /// let mut registry = SkillRegistry::new();
    /// let local = LocalSkillRegistry::open()?;
    /// let count = registry.sync_from_local(&local)?;
    /// info!("已从本地注册表加载 {} 个技能", count);
    /// ```
    pub fn sync_from_local(&mut self, local: &LocalSkillRegistry) -> anyhow::Result<usize> {
        local.sync_into(self)
    }
}

impl Default for SkillRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_registration() {
        let mut registry = SkillRegistry::new();
        let skill = SkillDef {
            id: "1".to_string(),
            name: "/export_schema".to_string(),
            display_name: "导出 Schema".to_string(),
            description: "导出 PostgreSQL 数据库 Schema".to_string(),
            version: "1.0.0".to_string(),
            author: Some("system".to_string()),
            script: Some("scripts/export_schema.lua".to_string()),
            script_lang: Some("lua".to_string()),
            triggers: vec!["导出".to_string(), "schema".to_string()],
            is_system: true,
            is_favorite: true,
            dependencies: vec![],
        };

        registry.register(skill);
        assert_eq!(registry.len(), 1);
        assert!(registry.get("/export_schema").is_some());
        assert_eq!(registry.list_commands().len(), 1);
        assert_eq!(registry.list_favorites().len(), 1);
    }

    #[test]
    fn test_skill_matching() {
        let mut registry = SkillRegistry::new();
        registry.register(SkillDef {
            id: "1".to_string(),
            name: "/export_schema".to_string(),
            display_name: "导出 Schema".to_string(),
            description: "导出数据库 Schema".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            script: None,
            script_lang: None,
            triggers: vec!["导出".to_string(), "schema".to_string()],
            is_system: true,
            is_favorite: false,
            dependencies: vec![],
        });

        let matched = registry.match_skills("我想导出数据库 schema");
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].name, "/export_schema");
    }

    #[test]
    fn test_command_index() {
        let mut registry = SkillRegistry::new();
        registry.register(SkillDef {
            id: "2".to_string(),
            name: "/help".to_string(),
            display_name: "帮助".to_string(),
            description: "显示帮助信息".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            script: None,
            script_lang: None,
            triggers: vec!["帮助".to_string()],
            is_system: true,
            is_favorite: false,
            dependencies: vec![],
        });

        assert!(registry.get_by_command("/help").is_some());
    }
}
