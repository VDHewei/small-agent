//! # 知识库模块 (Knowledge Base)
//!
//! 负责加载和管理系统的运行时知识，包括：
//! - system.md — 系统整体说明文档
//! - user.md — 用户使用说明
//! - Swagger/OpenAPI 文档（各模块接口定义）
//! - 模板脚本（api_call.js, template.js 等）

pub mod swagger;

pub use swagger::{ApiExecutor, ApiExecutorConfig, DynamicApiTool};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

// pub use swagger::*; // 通过 knowledge 模块访问 swagger 功能

/// 知识文档类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KnowledgeType {
    /// 系统说明文档
    SystemDoc,
    /// 用户使用说明
    UserDoc,
    /// Swagger/OpenAPI 接口文档
    Swagger,
    /// 脚本模板
    ScriptTemplate,
    /// 其他文档
    Other(String),
}

/// 知识文档条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeEntry {
    /// 文档名称
    pub name: String,
    /// 文档类型
    pub doc_type: KnowledgeType,
    /// 文档内容（纯文本/Markdown）
    pub content: String,
    /// 文档路径
    pub source_path: Option<String>,
    /// 标签/关键词，用于快速检索
    pub tags: Vec<String>,
}

/// 知识库管理器
///
/// 负责从文件系统加载知识文档，并提供检索能力。
/// 启动时自动加载配置目录下的所有文档，注入到 Agent 的上下文中。
#[derive(Clone)]
pub struct KnowledgeBase {
    /// 所有知识条目（名称 -> 条目）
    entries: HashMap<String, KnowledgeEntry>,
    /// 按标签索引的知识条目
    tag_index: HashMap<String, Vec<String>>,
}

impl KnowledgeBase {
    /// 创建新的空知识库
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            tag_index: HashMap::new(),
        }
    }

    /// 从文件系统加载知识文档
    ///
    /// # 参数
    /// * `system_doc` — system.md 路径
    /// * `user_doc` — user.md 路径
    /// * `swagger_dir` — Swagger 文档目录路径
    pub fn load(
        system_doc: Option<&Path>,
        user_doc: Option<&Path>,
        swagger_dir: Option<&Path>,
    ) -> anyhow::Result<Self> {
        let mut kb = KnowledgeBase::new();

        if let Some(path) = system_doc {
            if path.exists() {
                let content = std::fs::read_to_string(path)
                    .map_err(|e| anyhow::anyhow!("读取系统文档失败: {}", e))?;
                kb.add_entry(KnowledgeEntry {
                    name: "system.md".to_string(),
                    doc_type: KnowledgeType::SystemDoc,
                    content,
                    source_path: Some(path.to_string_lossy().to_string()),
                    tags: vec!["system".to_string(), "文档".to_string()],
                });
            }
        }

        if let Some(path) = user_doc {
            if path.exists() {
                let content = std::fs::read_to_string(path)
                    .map_err(|e| anyhow::anyhow!("读取用户文档失败: {}", e))?;
                kb.add_entry(KnowledgeEntry {
                    name: "user.md".to_string(),
                    doc_type: KnowledgeType::UserDoc,
                    content,
                    source_path: Some(path.to_string_lossy().to_string()),
                    tags: vec!["user".to_string(), "使用说明".to_string()],
                });
            }
        }

        if let Some(dir) = swagger_dir {
            if dir.exists() {
                swagger::load_swagger_docs(dir, &mut kb)?;
            }
        }

        Ok(kb)
    }

    /// 添加知识条目
    pub fn add_entry(&mut self, entry: KnowledgeEntry) {
        let name = entry.name.clone();
        let tags = entry.tags.clone();
        self.entries.insert(name.clone(), entry);
        for tag in tags {
            self.tag_index
                .entry(tag)
                .or_insert_with(Vec::new)
                .push(name.clone());
        }
    }

    /// 按名称获取知识条目
    pub fn get(&self, name: &str) -> Option<&KnowledgeEntry> {
        self.entries.get(name)
    }

    /// 按标签搜索知识条目
    pub fn search_by_tag(&self, tag: &str) -> Vec<&KnowledgeEntry> {
        self.tag_index
            .get(tag)
            .map(|names| {
                names
                    .iter()
                    .filter_map(|n| self.entries.get(n))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 全文搜索知识库
    pub fn search(&self, query: &str) -> Vec<&KnowledgeEntry> {
        let q = query.to_lowercase();
        self.entries
            .values()
            .filter(|e| {
                e.name.to_lowercase().contains(&q)
                    || e.content.to_lowercase().contains(&q)
                    || e.tags.iter().any(|t| t.to_lowercase().contains(&q))
            })
            .collect()
    }

    /// 获取所有知识条目的名称列表
    pub fn list_names(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    /// 获取所有知识条目的数量
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 将知识库内容格式化为系统提示词上下文
    pub fn format_context(&self) -> String {
        let mut context = String::new();
        context.push_str("## 系统知识库\n\n");
        for entry in self.entries.values() {
            context.push_str(&format!("### {}\n", entry.name));
            context.push_str(&format!("类型: {:?}\n", entry.doc_type));
            context.push_str("内容:\n");
            context.push_str(&entry.content);
            context.push_str("\n\n---\n\n");
        }
        context
    }

    /// 获取所有知识条目的引用列表
    ///
    /// 返回当前加载的所有知识库条目，供 API 和 UI 使用。
    pub fn all_entries(&self) -> Vec<crate::knowledge::KnowledgeEntry> {
        self.entries.values().cloned().collect()
    }
}

impl Default for KnowledgeBase {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_knowledge_base_basic() {
        let mut kb = KnowledgeBase::new();
        let entry = KnowledgeEntry {
            name: "test.md".to_string(),
            doc_type: KnowledgeType::Other("测试".to_string()),
            content: "这是一个测试文档".to_string(),
            source_path: None,
            tags: vec!["test".to_string(), "example".to_string()],
        };
        kb.add_entry(entry);
        assert_eq!(kb.len(), 1);
        assert!(kb.get("test.md").is_some());
        assert_eq!(kb.search_by_tag("test").len(), 1);
        assert_eq!(kb.search("测试").len(), 1);
    }

    #[test]
    fn test_full_text_search() {
        let mut kb = KnowledgeBase::new();
        kb.add_entry(KnowledgeEntry {
            name: "api.md".to_string(),
            doc_type: KnowledgeType::SystemDoc,
            content: "API 接口说明：用户登录、注册等功能".to_string(),
            source_path: None,
            tags: vec!["api".to_string()],
        });
        kb.add_entry(KnowledgeEntry {
            name: "guide.md".to_string(),
            doc_type: KnowledgeType::UserDoc,
            content: "用户使用指南".to_string(),
            source_path: None,
            tags: vec!["guide".to_string()],
        });
        assert_eq!(kb.search("登录").len(), 1);
        assert_eq!(kb.search("用户").len(), 2);
    }
}
