//! # Swagger/OpenAPI 文档解析模块
//!
//! 动态加载各模块的 Swagger/OpenAPI 接口文档（支持 JSON 和 YAML 格式），
//! 将每个 API 端点解析为结构化的工具定义，供 Agent 调用。
//!
//! # 模块功能
//!
//! 1. **Swagger 解析** — 从 JSON/YAML 文档中提取 API 端点、参数、描述
//! 2. **工具注册** — 将解析的 API 端点注册为 DynamicApiTool（可被 ExpertAgent 调用）
//! 3. **API 执行** — ApiExecutor 包装 HTTP 客户端，支持 GET/POST/PUT/DELETE/PATCH
//! 4. **Rig 集成** — DynamicApiTool 可注册为 Rig 框架的 Tool trait 实现
//!
//! # 使用方式
//!
//! ```rust,ignore
//! // 1. 从知识库解析 Swagger
//! let registry = SwaggerRegistry::from_knowledge(&kb);
//!
//! // 2. 创建 API 执行器
//! let executor = ApiExecutor::new(registry);
//!
//! // 3. 通过名称查找并执行工具
//! let result = executor.call_tool("get_users", serde_json::json!({"page": 1})).await?;
//! ```

use std::path::Path;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use super::{KnowledgeBase, KnowledgeEntry, KnowledgeType};

/// Swagger/OpenAPI 文档的顶层结构（简化版，只解析需要的字段）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwaggerDoc {
    #[serde(default)]
    pub openapi: Option<String>,
    #[serde(default)]
    pub swagger: Option<String>,
    #[serde(default)]
    pub info: Option<SwaggerInfo>,
    #[serde(default)]
    pub paths: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub base_path: Option<String>,
    #[serde(default)]
    pub servers: Vec<SwaggerServer>,
    #[serde(default)]
    pub definitions: Option<serde_json::Value>,
    #[serde(default)]
    pub components: Option<serde_json::Value>,
}

/// Swagger 接口信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwaggerInfo {
    pub title: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
}

/// Swagger 服务器信息 (OpenAPI 3.x)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwaggerServer {
    pub url: String,
    pub description: Option<String>,
}

/// 解析后的 API 工具定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiToolDef {
    /// 工具名称（如 "get_user_list"）
    pub name: String,
    /// HTTP 方法
    pub method: String,
    /// 接口路径（如 "/api/v1/users"）
    pub path: String,
    /// 接口描述
    pub description: String,
    /// 请求参数
    pub parameters: Vec<ApiParameter>,
    /// 所属模块
    pub module: String,
}

/// API 参数定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiParameter {
    /// 参数名称
    pub name: String,
    /// 参数位置：query / path / header / body
    pub location: String,
    /// 参数类型
    pub param_type: String,
    /// 是否必填
    pub required: bool,
    /// 参数描述
    pub description: Option<String>,
}

/// Swagger API 工具注册器
pub struct SwaggerRegistry {
    /// 所有已解析的 API 工具定义
    pub tools: Vec<ApiToolDef>,
}

impl SwaggerRegistry {
    /// 创建空的 Swagger 注册器
    pub fn new() -> Self {
        Self { tools: Vec::new() }
    }

    /// 从 KnowledgeBase 中的 Swagger 条目解析所有 API 工具
    pub fn from_knowledge(kb: &KnowledgeBase) -> Self {
        let mut registry = SwaggerRegistry::new();
        let swagger_entries = kb.search_by_tag("swagger");
        for entry in swagger_entries {
            if let Err(e) = registry.parse_entry(entry) {
                warn!("解析 Swagger 文档 '{}' 失败: {}", entry.name, e);
            }
        }
        registry
    }

    /// 解析单个知识条目中的 Swagger 内容
    fn parse_entry(&mut self, entry: &KnowledgeEntry) -> anyhow::Result<()> {
        let content = &entry.content;
        if let Ok(doc) = serde_json::from_str::<SwaggerDoc>(content) {
            self.parse_doc(doc, entry);
            return Ok(());
        }
        if let Ok(doc) = serde_yaml::from_str::<SwaggerDoc>(content) {
            self.parse_doc(doc, entry);
            return Ok(());
        }
        anyhow::bail!("无法解析 Swagger 文档内容（不是有效的 JSON 或 YAML）");
    }

    /// 解析 SwaggerDoc 并提取 API 工具定义
    fn parse_doc(&mut self, doc: SwaggerDoc, entry: &KnowledgeEntry) {
        let module = doc
            .info
            .as_ref()
            .and_then(|i| i.title.clone())
            .unwrap_or_else(|| {
                entry
                    .name
                    .trim_end_matches(".json")
                    .trim_end_matches(".yaml")
                    .to_string()
            });

        let base_path = doc
            .servers
            .first()
            .map(|s| s.url.trim_end_matches('/').to_string())
            .or_else(|| doc.base_path.clone())
            .unwrap_or_default();

        for (path_str, path_item) in &doc.paths {
            if let Some(obj) = path_item.as_object() {
                for (method, operation) in obj {
                    let method = method.to_uppercase();
                    if let Some(op_obj) = operation.as_object() {
                        let description = op_obj
                            .get("summary")
                            .and_then(|v| v.as_str())
                            .or_else(|| op_obj.get("description").and_then(|v| v.as_str()))
                            .unwrap_or("")
                            .to_string();

                        let tool_name = format!(
                            "{}_{}",
                            method.to_lowercase(),
                            path_str
                                .trim_start_matches('/')
                                .replace('/', "_")
                                .replace('{', "")
                                .replace('}', "")
                        );

                        let mut parameters = Vec::new();
                        if let Some(params) = op_obj.get("parameters").and_then(|v| v.as_array()) {
                            for param in params {
                                if let Some(param_obj) = param.as_object() {
                                    let name = param_obj
                                        .get("name")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("unknown")
                                        .to_string();
                                    let location = param_obj
                                        .get("in")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("query")
                                        .to_string();
                                    let param_type = param_obj
                                        .get("type")
                                        .and_then(|v| v.as_str())
                                        .or_else(|| {
                                            param_obj
                                                .get("schema")
                                                .and_then(|s| s.get("type"))
                                                .and_then(|v| v.as_str())
                                        })
                                        .unwrap_or("string")
                                        .to_string();
                                    let required = param_obj
                                        .get("required")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(false);
                                    let desc = param_obj
                                        .get("description")
                                        .and_then(|v| v.as_str())
                                        .map(|s| s.to_string());

                                    parameters.push(ApiParameter {
                                        name,
                                        location,
                                        param_type,
                                        required,
                                        description: desc,
                                    });
                                }
                            }
                        }

                        let full_path = format!("{}{}", base_path, path_str);
                        self.tools.push(ApiToolDef {
                            name: tool_name,
                            method: method.clone(),
                            path: full_path,
                            description,
                            parameters,
                            module: module.clone(),
                        });
                    }
                }
            }
        }

        info!(
            "从 Swagger 文档 '{}' 解析了 {} 个 API 工具",
            entry.name,
            self.tools.len()
        );
    }

    /// 获取所有 API 工具定义
    pub fn all_tools(&self) -> &[ApiToolDef] {
        &self.tools
    }

    /// 按模块名获取工具
    pub fn get_tools_by_module(&self, module: &str) -> Vec<&ApiToolDef> {
        self.tools.iter().filter(|t| t.module == module).collect()
    }

    /// 将工具定义格式化为系统提示上下文
    pub fn format_tools_context(&self) -> String {
        let mut ctx = String::new();
        ctx.push_str("## 可用的系统 API 工具\n\n");
        for tool in &self.tools {
            ctx.push_str(&format!(
                "- **{}**: `{} {}` — {}\n",
                tool.name, tool.method, tool.path, tool.description
            ));
            if !tool.parameters.is_empty() {
                ctx.push_str("  参数:\n");
                for p in &tool.parameters {
                    ctx.push_str(&format!(
                        "    - `{}` ({}, {}): {}{}\n",
                        p.name,
                        p.location,
                        p.param_type,
                        p.description.as_deref().unwrap_or(""),
                        if p.required { " [必填]" } else { "" }
                    ));
                }
            }
        }
        ctx
    }
}

impl Default for SwaggerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ====================================================================
// DynamicApiTool — Swagger API 工具桥接
// ====================================================================

/// API 执行器配置
///
/// 控制 API 调用的基本行为，包括基础 URL、认证头和超时设置。
#[derive(Debug, Clone)]
pub struct ApiExecutorConfig {
    /// 基础 URL（如 http://localhost:8080/api/v1）
    pub base_url: Option<String>,
    /// 全局请求头（用于认证等）
    pub headers: Vec<(String, String)>,
    /// 请求超时秒数
    pub timeout_seconds: u64,
}

impl Default for ApiExecutorConfig {
    fn default() -> Self {
        Self {
            base_url: None,
            headers: Vec::new(),
            timeout_seconds: 30,
        }
    }
}

/// 动态 API 工具
///
/// 将一个 Swagger ApiToolDef 包装为可执行的 API 调用工具。
/// 支持：
/// - 路径参数替换（{param} → value）
/// - 查询参数拼接
/// - 请求头注入
/// - 多种 HTTP 方法（GET, POST, PUT, DELETE, PATCH）
///
/// 可注册为 Rig 框架的 Tool trait 实现，供 LLM Agent 调用。
#[derive(Debug, Clone)]
pub struct DynamicApiTool {
    /// API 工具定义（从 Swagger 解析）
    pub tool_def: ApiToolDef,
    /// 执行器配置
    pub config: ApiExecutorConfig,
}

impl DynamicApiTool {
    /// 从 ApiToolDef 创建 DynamicApiTool
    pub fn from_def(tool_def: ApiToolDef) -> Self {
        Self {
            tool_def,
            config: ApiExecutorConfig::default(),
        }
    }

    /// 从 ApiToolDef 创建 DynamicApiTool 并指定配置
    pub fn from_def_with_config(tool_def: ApiToolDef, config: ApiExecutorConfig) -> Self {
        Self { tool_def, config }
    }

    /// 获取工具的显示名称
    pub fn display_name(&self) -> &str {
        &self.tool_def.name
    }

    /// 获取工具的描述
    pub fn description(&self) -> &str {
        &self.tool_def.description
    }

    /// 获取工具的 HTTP 方法和路径
    pub fn method_and_path(&self) -> (&str, &str) {
        (&self.tool_def.method, &self.tool_def.path)
    }

    /// 将参数 JSON 转换为 (完整路径, 查询字符串, 请求体)
    ///
    /// # 参数处理
    ///
    /// 根据 ApiParameter 的 location 字段：
    /// - `path`: 替换路径中的 `{paramName}` 占位符
    /// - `query`: 拼接为 URL 查询参数
    /// - `header`: 添加到请求头
    /// - `body`: 保留为请求体 JSON
    fn build_request(
        &self,
        args: &serde_json::Value,
    ) -> anyhow::Result<(String, Vec<(String, String)>, Vec<(String, String)>, Option<serde_json::Value>)> {
        let mut path = self.tool_def.path.clone();
        let mut query_params: Vec<(String, String)> = Vec::new();
        let mut headers: Vec<(String, String)> = Vec::new();
        let mut body: Option<serde_json::Value> = None;

        // 注入全局请求头
        for (key, value) in &self.config.headers {
            headers.push((key.clone(), value.clone()));
        }

        for param in &self.tool_def.parameters {
            // 从 args 中获取参数值
            let param_value = args.get(&param.name);
            if param_value.is_none() && param.required {
                anyhow::bail!("缺少必填参数: {} ({})", param.name, param.location);
            }

            let value = match param_value {
                Some(v) => v.to_string().trim_matches('"').to_string(),
                None => continue,
            };

            match param.location.as_str() {
                "path" => {
                    // 替换路径中的 {paramName}
                    path = path.replace(&format!("{{{}}}", param.name), &value);
                }
                "query" => {
                    query_params.push((param.name.clone(), value));
                }
                "header" => {
                    headers.push((param.name.clone(), value));
                }
                "body" => {
                    body = param_value.cloned();
                }
                _ => {
                    // 默认作为 query 参数
                    query_params.push((param.name.clone(), value));
                }
            }
        }

        // 如果没有 body 但 args 中有其他参数未被识别为 path/query/header，
        // 将整个 args 作为 body（适用于 POST/PUT 等）
        if body.is_none() && args.is_object() && !args.as_object().unwrap().is_empty() {
            // 检查是否有未使用的参数
            let used_params: std::collections::HashSet<&str> = self
                .tool_def
                .parameters
                .iter()
                .map(|p| p.name.as_str())
                .collect();

            let unused: serde_json::Map<String, serde_json::Value> = args
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, _)| !used_params.contains(k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();

            if !unused.is_empty()
                && matches!(self.tool_def.method.as_str(), "POST" | "PUT" | "PATCH")
            {
                body = Some(serde_json::Value::Object(unused));
            }
        }

        Ok((path, query_params, headers, body))
    }

    /// 执行 API 调用
    ///
    /// 使用 reqwest HTTP 客户端发送请求。
    ///
    /// # 参数
    /// * `args` — 调用参数 JSON，包含 path/query/body 参数
    ///
    /// # 返回
    /// API 响应的 JSON 结果
    pub async fn execute(&self, args: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
        let (path, query_params, headers, body) = self.build_request(args)?;

        // 构建完整 URL
        let base_url = self.config.base_url.as_deref().unwrap_or("");
        let full_url = if base_url.is_empty() {
            path.clone()
        } else {
            format!("{}{}", base_url.trim_end_matches('/'), path)
        };

        info!(
            "DynamicApiTool 调用: {} {}, 参数={:?}",
            self.tool_def.method, full_url, args
        );

        // 创建 HTTP 客户端
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(self.config.timeout_seconds))
            .build()
            .map_err(|e| anyhow::anyhow!("创建 HTTP 客户端失败: {}", e))?;

        // 构建请求
        let method = self.tool_def.method.parse::<reqwest::Method>()
            .map_err(|e| anyhow::anyhow!("无效的 HTTP 方法 '{}': {}", self.tool_def.method, e))?;

        let mut request = client.request(method, &full_url);

        // 添加请求头
        for (key, value) in &headers {
            request = request.header(key, value);
        }

        // 添加查询参数
        if !query_params.is_empty() {
            request = request.query(&query_params);
        }

        // 添加请求体
        if let Some(body_value) = &body {
            request = request.json(body_value);
        }

        // 发送请求
        let response = request
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("API 请求失败: {}", e))?;

        let status = response.status();

        // 解析响应
        let response_body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| anyhow::anyhow!("解析 API 响应失败: {}", e))?;

        info!("DynamicApiTool 响应: 状态码={}", status);

        Ok(serde_json::json!({
            "status_code": status.as_u16(),
            "success": status.is_success(),
            "data": response_body
        }))
    }
}

/// API 执行器
///
/// 统一管理所有 Swagger API 工具的注册和执行。
/// 提供以下功能：
/// - 按名称查找工具
/// - 按模块查找工具
/// - 按关键词搜索工具
/// - 执行指定工具
/// - 批量注册所有工具到 Rig Agent
///
/// # 示例
///
/// ```rust,ignore
/// let executor = ApiExecutor::new(registry);
/// let result = executor.call_tool("get_users", json!({"page": 1})).await?;
/// ```
pub struct ApiExecutor {
    /// 所有动态 API 工具
    pub tools: Vec<DynamicApiTool>,
    /// 工具名称索引
    name_index: std::collections::HashMap<String, usize>,
    /// 执行器配置
    config: ApiExecutorConfig,
}

impl ApiExecutor {
    /// 创建新的 API 执行器
    ///
    /// 自动将 SwaggerRegistry 中的所有工具定义转换为 DynamicApiTool。
    pub fn new(registry: SwaggerRegistry) -> Self {
        let mut tools = Vec::new();
        let mut name_index = std::collections::HashMap::new();
        let config = ApiExecutorConfig::default();

        for (i, tool_def) in registry.tools.into_iter().enumerate() {
            let name = tool_def.name.clone();
            let tool = DynamicApiTool::from_def(tool_def);
            name_index.insert(name, i);
            tools.push(tool);
        }

        Self {
            tools,
            name_index,
            config,
        }
    }

    /// 创建 API 执行器并指定配置
    pub fn new_with_config(registry: SwaggerRegistry, config: ApiExecutorConfig) -> Self {
        let config_clone = config.clone();
        let mut executor = Self::new(registry);
        executor.config = config;
        // 更新所有工具配置
        for tool in &mut executor.tools {
            tool.config = config_clone.clone();
        }
        executor
    }

    /// 按名称查找工具
    pub fn get_tool(&self, name: &str) -> Option<&DynamicApiTool> {
        self.name_index
            .get(name)
            .and_then(|&i| self.tools.get(i))
    }

    /// 按模块名获取工具列表
    pub fn get_tools_by_module(&self, module: &str) -> Vec<&DynamicApiTool> {
        self.tools
            .iter()
            .filter(|t| t.tool_def.module == module)
            .collect()
    }

    /// 按关键词搜索工具（名称、路径、描述）
    pub fn search_tools(&self, query: &str) -> Vec<&DynamicApiTool> {
        let q = query.to_lowercase();
        self.tools
            .iter()
            .filter(|t| {
                t.tool_def.name.to_lowercase().contains(&q)
                    || t.tool_def.path.to_lowercase().contains(&q)
                    || t.tool_def.description.to_lowercase().contains(&q)
                    || t.tool_def.module.to_lowercase().contains(&q)
            })
            .collect()
    }

    /// 执行指定名称的 API 工具
    ///
    /// # 参数
    /// * `tool_name` — 工具名称（如 "get_users"）
    /// * `args` — 调用参数 JSON
    ///
    /// # 返回
    /// API 执行结果 JSON
    pub async fn call_tool(
        &self,
        tool_name: &str,
        args: serde_json::Value,
    ) -> anyhow::Result<serde_json::Value> {
        let tool = self
            .get_tool(tool_name)
            .ok_or_else(|| anyhow::anyhow!("未找到工具: {}", tool_name))?;

        tool.execute(&args).await
    }

    /// 获取所有工具数量
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    /// 获取所有工具的引用
    pub fn all_tools(&self) -> &[DynamicApiTool] {
        &self.tools
    }

    /// 更新全局配置（会应用到所有已有工具）
    pub fn update_config(&mut self, config: ApiExecutorConfig) {
        self.config = config.clone();
        for tool in &mut self.tools {
            tool.config = config.clone();
        }
    }
}

/// 从目录加载所有 Swagger 文档到知识库
pub(crate) fn load_swagger_docs(dir: &Path, kb: &mut KnowledgeBase) -> anyhow::Result<()> {
    if !dir.is_dir() {
        anyhow::bail!("Swagger 目录不存在: {:?}", dir);
    }

    let mut count = 0u32;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let is_swagger = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| matches!(ext, "json" | "yaml" | "yml"))
            .unwrap_or(false);
        if !is_swagger {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        let content = std::fs::read_to_string(&path)
            .map_err(|e| anyhow::anyhow!("读取 Swagger 文件 {:?} 失败: {}", path, e))?;
        kb.add_entry(KnowledgeEntry {
            name: file_name,
            doc_type: KnowledgeType::Swagger,
            content,
            source_path: Some(path.to_string_lossy().to_string()),
            tags: vec!["swagger".to_string(), "openapi".to_string(), "api".to_string()],
        });
        count += 1;
    }
    info!("已加载 {} 个 Swagger 文档", count);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_swagger_json() {
        let swagger_content = r#"{
            "openapi": "3.0.0",
            "info": { "title": "测试 API", "version": "1.0.0" },
            "servers": [{ "url": "http://localhost:8080/api/v1" }],
            "paths": {
                "/users": {
                    "get": {
                        "summary": "获取用户列表",
                        "parameters": [
                            { "name": "page", "in": "query", "type": "integer", "required": false }
                        ]
                    }
                },
                "/users/{id}": {
                    "get": {
                        "summary": "获取单个用户",
                        "parameters": [
                            { "name": "id", "in": "path", "type": "string", "required": true }
                        ]
                    }
                }
            }
        }"#;

        let kb_entry = KnowledgeEntry {
            name: "test_api.json".to_string(),
            doc_type: KnowledgeType::Swagger,
            content: swagger_content.to_string(),
            source_path: None,
            tags: vec!["swagger".to_string()],
        };

        let mut registry = SwaggerRegistry::new();
        registry.parse_entry(&kb_entry).unwrap();
        assert_eq!(registry.tools.len(), 2);
        assert_eq!(registry.tools[0].name, "get_users");
        assert_eq!(registry.tools[1].name, "get_users_id");
    }

    #[test]
    fn test_empty_swagger() {
        let registry = SwaggerRegistry::new();
        assert!(registry.tools.is_empty());
    }
}
