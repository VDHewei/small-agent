//! # Expert 模式智能体
//!
//! 专家编程模式，负责：
//! - 代码生成（Go, TypeScript, Rust, SQL）
//! - 系统 API 调用（基于 Swagger 动态工具）
//! - 沙箱脚本执行与验证
//! - 多步推理与复杂任务分解
//!
//! # 业务逻辑说明
//!
//! 处理流程：
//! 1. 构建系统提示上下文（含 Swagger 工具、沙箱能力、会话历史）
//! 2. 获取会话历史（最近 10 条）
//! 3. 分析用户请求中的编程任务类型
//! 4. 尝试通过 Rig Agent 调用 LLM 生成回复（LLM 可用时）
//! 5. LLM 不可用时降级为任务模板引擎，根据 task_type 生成针对性的回复
//! 6. 对 API 调用类任务，注入 Swagger 工具上下文
//! 7. 对代码生成类任务，注入沙箱执行能力
//!
//! Rig 集成说明：
//! - `rig = "0.39"` 已在 Cargo.toml 中声明
//! - 当 LLM 服务可用时，Rig Agent 自动接管回复生成
//! - LLM 不可用时，使用 ExpertTemplate 降级生成回复
//! - Swagger 工具将作为 Rig Tool 注册到 Agent

use tracing::{info, warn};

use super::{AgentContext, AgentMode, AgentResponse};
use crate::knowledge::swagger::SwaggerRegistry;

/// Expert 模式智能体
///
/// 使用重量级模型（如 deepseek-r1:7b）进行复杂推理和代码生成。
pub struct ExpertAgent {
    /// Agent 上下文环境
    context: AgentContext,
    /// Swagger API 工具注册器（从知识库解析）
    swagger_registry: Option<SwaggerRegistry>,
}

impl ExpertAgent {
    /// 创建新的 Expert 模式智能体
    ///
    /// 自动从知识库中加载并解析 Swagger 文档，构建 API 工具注册器。
    pub fn new(context: AgentContext) -> Self {
        let swagger_registry = if !context.knowledge.is_empty() {
            let registry = SwaggerRegistry::from_knowledge(&context.knowledge);
            if registry.all_tools().is_empty() {
                info!("未找到 Swagger API 工具定义");
                None
            } else {
                info!(
                    "已加载 {} 个 Swagger API 工具",
                    registry.all_tools().len()
                );
                Some(registry)
            }
        } else {
            None
        };

        Self {
            context,
            swagger_registry,
        }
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
    /// 1. 构建系统提示上下文（含 Swagger 工具、沙箱能力）
    /// 2. 获取会话历史（最近 10 条）
    /// 3. 分析用户请求中的编程任务类型（通过 analyze_task）
    /// 4. 构建完整 Prompt 并尝试通过 Rig Agent 生成回复
    /// 5. Rig Agent 不可用时降级为 ExpertTemplate 模板引擎
    /// 6. 对 API 调用类任务附加 Swagger 工具上下文
    /// 7. 记录响应到会话
    pub async fn process_message(
        &self,
        tenant_id: &str,
        session_id: &str,
        message: &str,
    ) -> AgentResponse {
        info!(
            "Expert 模式处理消息: 租户={}, 会话={}, 内容={}",
            tenant_id, session_id, message
        );

        // ================================================================
        // 步骤 1: 构建系统提示上下文（含 Swagger 工具、沙箱能力）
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
        // 步骤 3: 分析用户请求中的编程任务类型
        // ================================================================
        let task_type = self.analyze_task(message);

        // ================================================================
        // 步骤 4: 生成回复
        // ================================================================
        let response_content = self
            .generate_response(&system_context, &history, task_type.as_str(), message)
            .await;

        info!(
            "Expert 模式响应完成: 租户={}, 会话={}, 任务类型={}, 回复长度={}",
            tenant_id,
            session_id,
            task_type,
            response_content.len()
        );

        AgentResponse {
            content: response_content,
            mode: AgentMode::Expert,
            has_ui_actions: false,
            ui_actions: Vec::new(),
            session_id: Some(session_id.to_string()),
        }
    }

    /// 生成回复
    ///
    /// 通过以下步骤生成回复：
    /// 1. 尝试通过 Rig Agent 调用 LLM（需启用 llm feature）
    /// 2. LLM 不可用时降级为 ExpertTemplate 模板引擎
    ///
    /// 模板引擎根据 task_type 生成针对性的回复：
    /// - "数据库/SQL 操作" → SQL 代码模板 + 最佳实践
    /// - "API 调用" → Swagger 工具列表 + 调用示例
    /// - "Go 代码" → Go 代码模板 + 项目结构建议
    /// - "TypeScript/JavaScript 代码" → TS 代码模板 + 类型定义
    /// - "Rust 代码" → Rust 代码模板 + 编译建议
    /// - "Lua 脚本" → Lua 脚本模板 + 沙箱说明
    /// - "Python 脚本" → Python 脚本模板 + 沙箱说明
    /// - "一般编程任务" → 通用的编程引导
    async fn generate_response(
        &self,
        _system_context: &str,
        _history: &[crate::memory::tenant::Message],
        task_type: &str,
        message: &str,
    ) -> String {
        // ----------------------------------------------------------------
        // 1. 尝试通过 Rig Agent 调用 LLM
        // ----------------------------------------------------------------
        #[cfg(feature = "llm")]
        {
            let llm_result = self
                .try_llm_response(system_context, history, task_type, message)
                .await;
            if let Some(response) = llm_result {
                return response;
            }
        }

        // ----------------------------------------------------------------
        // 2. LLM 不可用时，使用 ExpertTemplate 降级
        // ----------------------------------------------------------------
        self.expert_template_response(task_type, message)
    }

    /// 尝试通过 LLM 引擎生成回复
    ///
    /// 从配置中读取 expert_model 配置（api_base, api_key, model_name, temperature, max_tokens），
    /// 构造 ExpertEngine，将系统上下文（含 Swagger 工具）+ 会话历史 + 任务类型打包后调用 LLM。
    async fn try_llm_response(
        &self,
        system_context: &str,
        history: &[crate::memory::tenant::Message],
        task_type: &str,
        message: &str,
    ) -> Option<String> {
        use crate::llm::expert::ExpertEngine;

        // 从 AppConfig.expert_model 构建 Expert 引擎
        let mut engine = ExpertEngine::from_config(
            &self.context.config,
            self.context.i18n.llm_expert_system_prompt().to_string(),
        );

        // 注册 Swagger API 工具上下文
        if let Some(registry) = &self.swagger_registry {
            let swagger_ctx = registry.format_tools_context();
            engine.register_swagger_context(&swagger_ctx);
            info!(
                "ExpertAgent 已注入 Swagger API 上下文，长度={}",
                swagger_ctx.len()
            );
        }

        info!(
            "ExpertAgent 调用 LLM: model={}, task_type={}, context_len={}, history_len={}",
            engine.model_name(),
            task_type,
            system_context.len(),
            history.len()
        );

        match engine
            .expert_response(system_context, history, task_type, message)
            .await
        {
            Ok(response) => {
                info!("ExpertAgent LLM 调用成功: 响应长度={}", response.len());
                Some(response)
            }
            Err(e) => {
                warn!("ExpertAgent LLM 调用失败，降级到模板引擎: {}", e);
                None
            }
        }
    }

    /// Expert 模式模板引擎
    ///
    /// 根据 task_type 生成针对性的编程/API 调用回复。
    ///
    /// # 回复策略
    ///
    /// 每种任务类型生成的内容包括：
    /// - 该类型的代码模板或调用示例
    /// - 最佳实践建议
    /// - 可用的工具（Swagger API / 沙箱）
    /// - 下一步操作建议
    fn expert_template_response(
        &self,
        task_type: &str,
        message: &str,
    ) -> String {
        match task_type {
            "数据库/SQL 操作" => self.sql_response(message),
            "API 调用" => self.api_response(message),
            "Go 代码" => self.go_response(message),
            "TypeScript/JavaScript 代码" => self.ts_response(message),
            "Rust 代码" => self.rust_response(message),
            "Lua 脚本" => self.lua_response(message),
            "Python 脚本" => self.python_response(message),
            _ => self.general_coding_response(message),
        }
    }

    /// SQL 代码生成回复
    fn sql_response(&self, message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 📊 数据库/SQL 操作\n\n");
        response.push_str("根据您的请求，我将协助您完成数据库操作。\n\n");

        // 检测操作类型
        let msg_lower = message.to_lowercase();
        let operation_type = if msg_lower.contains("select")
            || msg_lower.contains("查询")
            || msg_lower.contains("get")
            || msg_lower.contains("查询")
        {
            "查询 (SELECT)"
        } else if msg_lower.contains("insert")
            || msg_lower.contains("新增")
            || msg_lower.contains("create")
        {
            "新增 (INSERT)"
        } else if msg_lower.contains("update")
            || msg_lower.contains("修改")
            || msg_lower.contains("编辑")
        {
            "更新 (UPDATE)"
        } else if msg_lower.contains("delete")
            || msg_lower.contains("删除")
            || msg_lower.contains("drop")
        {
            "删除 (DELETE)"
        } else if msg_lower.contains("create table")
            || msg_lower.contains("建表")
            || msg_lower.contains("schema")
        {
            "建表/Schema (DDL)"
        } else {
            "通用 SQL"
        };

        response.push_str(&format!("**检测到操作类型**: {}\n\n", operation_type));

        response.push_str("### SQL 编写指南\n\n");
        response.push_str("```sql\n");
        response.push_str("-- 请根据您的具体需求编写 SQL\n");
        response.push_str("-- 示例：");
        match operation_type {
            "查询 (SELECT)" => {
                response.push_str("\nSELECT * FROM table_name WHERE condition;\n");
                response.push_str("-- 建议使用 EXPLAIN ANALYZE 分析查询性能\n");
            }
            "新增 (INSERT)" => {
                response.push_str("\nINSERT INTO table_name (col1, col2) VALUES (val1, val2);\n");
            }
            "更新 (UPDATE)" => {
                response.push_str("\nUPDATE table_name SET col1 = val1 WHERE condition;\n");
                response.push_str("-- ⚠️ 注意: 更新操作前请确认 WHERE 条件正确\n");
            }
            "删除 (DELETE)" => {
                response.push_str("\nDELETE FROM table_name WHERE condition;\n");
                response.push_str("-- ⚠️ 注意: 删除操作不可恢复，建议先 SELECT 确认\n");
            }
            "建表/Schema (DDL)" => {
                response.push_str("\nCREATE TABLE table_name (\n");
                response.push_str("    id SERIAL PRIMARY KEY,\n");
                response.push_str("    name VARCHAR(255) NOT NULL,\n");
                response.push_str("    created_at TIMESTAMP DEFAULT NOW()\n");
                response.push_str(");\n");
            }
            _ => {
                response.push_str("\n-- 请描述您的具体需求\n");
            }
        }
        response.push_str("```\n\n");

        // 添加沙箱执行提示
        response.push_str("### 执行方式\n\n");
        response.push_str("1. **直接执行**: 将 SQL 复制到数据库客户端执行\n");
        response.push_str("2. **沙箱验证**: 使用 Lua 沙箱进行语法检查\n");
        response.push_str("   ```lua\n");
        response.push_str("   -- Lua SQL 语法检查示例\n");
        response.push_str("   local sql = [[您的 SQL 语句]]\n");
        response.push_str("   print('SQL 长度: ' .. #sql)\n");
        response.push_str("   ```\n\n");

        response
    }

    /// API 调用回复
    fn api_response(&self, message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 🔌 API 调用\n\n");
        response.push_str("根据您的请求，我将协助您调用系统 API。\n\n");

        // 注入 Swagger API 工具列表
        if let Some(registry) = &self.swagger_registry {
            let tools = registry.all_tools();
            if !tools.is_empty() {
                response.push_str(&format!(
                    "### 可用的 API 接口（共 {} 个）\n\n",
                    tools.len()
                ));

                // 搜索匹配的 API
                let msg_lower = message.to_lowercase();
                let matched_tools: Vec<&crate::knowledge::swagger::ApiToolDef> = tools
                    .iter()
                    .filter(|t| {
                        t.name.to_lowercase().contains(&msg_lower)
                            || t.description.to_lowercase().contains(&msg_lower)
                            || t.path.to_lowercase().contains(&msg_lower)
                            || t.module.to_lowercase().contains(&msg_lower)
                    })
                    .collect();

                if !matched_tools.is_empty() {
                    response.push_str("**为您匹配到以下接口：**\n\n");
                    for tool in matched_tools.iter().take(5) {
                        response.push_str(&format!(
                            "- **{}**: `{} {}`\n",
                            tool.name, tool.method, tool.path
                        ));
                        if !tool.description.is_empty() {
                            response.push_str(&format!("  📝 {}\n", tool.description));
                        }
                        if !tool.parameters.is_empty() {
                            response.push_str("  参数:\n");
                            for p in &tool.parameters {
                                response.push_str(&format!(
                                    "  - `{}` ({}, {})",
                                    p.name, p.location, p.param_type
                                ));
                                if p.required {
                                    response.push_str(" [必填]");
                                }
                                response.push_str("\n");
                            }
                        }
                    }

                    if matched_tools.len() > 5 {
                        response.push_str(&format!(
                            "\n*（还有 {} 个匹配接口未显示）*\n",
                            matched_tools.len() - 5
                        ));
                    }
                } else {
                    // 显示所有模块的 API 摘要
                    response.push_str("所有可用的 API 模块：\n");
                    let mut modules: Vec<&str> = tools
                        .iter()
                        .map(|t| t.module.as_str())
                        .collect();
                    modules.sort();
                    modules.dedup();
                    for module in modules {
                        let count = tools.iter().filter(|t| t.module == module).count();
                        response.push_str(&format!("- **{}**: {} 个接口\n", module, count));
                    }
                }

                response.push_str("\n### API 调用示例\n\n");
                response.push_str("```bash\n");
                let first_tool = matched_tools
                    .first()
                    .copied()
                    .or_else(|| tools.first());
                if let Some(first) = first_tool {
                    response.push_str(&format!(
                        "# {} {}\n",
                        first.method, first.path
                    ));
                    response.push_str("# 参数: ...\n");
                } else {
                    response.push_str("# curl -X GET http://localhost:8080/api/v1/...\n");
                }
                response.push_str("```\n\n");

                response.push_str("### 对接方式\n\n");
                response.push_str("1. **HTTP 调用**: 使用 curl 或 Postman 直接调用\n");
                response.push_str("2. **沙箱脚本**: 使用 Lua 封装 API 调用\n");
                response.push_str("3. **切换到 Expert + LLM**: 输入 `/expert` 并描述需求，自动生成调用代码\n");
            } else {
                response.push_str("⚠️ 系统未加载任何 API 接口文档。\n");
                response.push_str("请确保 Swagger 文档已放置在 `docs/swagger/` 目录下。\n");
            }
        } else {
            response.push_str("⚠️ 系统未加载 API 接口文档。\n");
            response.push_str("请确保 Swagger 文档已放置在 `docs/swagger/` 目录下。\n");
        }

        response
    }

    /// Go 代码生成回复
    fn go_response(&self, _message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 🦫 Go 代码\n\n");
        response.push_str("根据您的请求，我将协助您编写 Go 代码。\n\n");

        response.push_str("### Go 代码模板\n\n");
        response.push_str("```go\n");
        response.push_str("package main\n\n");
        response.push_str("import (\n");
        response.push_str("    \"fmt\"\n");
        response.push_str(")\n\n");
        response.push_str("func main() {\n");
        response.push_str("    // TODO: 在这里实现您的业务逻辑\n");
        response.push_str("    fmt.Println(\"Hello, System Agent!\")\n");
        response.push_str("}\n");
        response.push_str("```\n\n");

        response.push_str("### 项目结构建议\n\n");
        response.push_str("- `cmd/` — 主程序入口\n");
        response.push_str("- `internal/` — 内部包（不被外部导入）\n");
        response.push_str("- `pkg/` — 可外部导入的公共库\n");
        response.push_str("- `api/` — API 定义（protobuf / OpenAPI）\n\n");

        response.push_str("### 构建与运行\n\n");
        response.push_str("```bash\n");
        response.push_str("go build -o myapp ./\n");
        response.push_str("go run main.go\n");
        response.push_str("```\n");

        response
    }

    /// TypeScript/JavaScript 代码生成回复
    fn ts_response(&self, _message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 📜 TypeScript/JavaScript 代码\n\n");
        response.push_str("根据您的请求，我将协助您编写 TypeScript/JavaScript 代码。\n\n");

        response.push_str("### TypeScript 代码模板\n\n");
        response.push_str("```typescript\n");
        response.push_str("interface ApiResponse<T> {\n");
        response.push_str("    success: boolean;\n");
        response.push_str("    data: T;\n");
        response.push_str("    error?: string;\n");
        response.push_str("}\n\n");
        response.push_str("async function callAgentApi(message: string): Promise<ApiResponse<any>> {\n");
        response.push_str("    const response = await fetch('/api/v1/agent/chat', {\n");
        response.push_str("        method: 'POST',\n");
        response.push_str("        headers: { 'Content-Type': 'application/json' },\n");
        response.push_str("        body: JSON.stringify({ message }),\n");
        response.push_str("    });\n");
        response.push_str("    return response.json();\n");
        response.push_str("}\n");
        response.push_str("```\n\n");

        response.push_str("### 沙箱执行\n\n");
        response.push_str("JavaScript 沙箱将在后续版本中支持（集成 deno_core）。\n");
        response.push_str("当前可改用 Lua 沙箱进行快速验证。\n");

        response
    }

    /// Rust 代码生成回复
    fn rust_response(&self, _message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 🦀 Rust 代码\n\n");
        response.push_str("根据您的请求，我将协助您编写 Rust 代码。\n\n");

        response.push_str("### Rust 代码模板\n\n");
        response.push_str("```rust\n");
        response.push_str("use anyhow::Result;\n\n");
        response.push_str("/// 您的业务逻辑函数\n");
        response.push_str("pub fn your_function() -> Result<String> {\n");
        response.push_str("    // TODO: 在这里实现您的业务逻辑\n");
        response.push_str("    Ok(\"Hello from Small Agent!\".to_string())\n");
        response.push_str("}\n\n");
        response.push_str("#[cfg(test)]\n");
        response.push_str("mod tests {\n");
        response.push_str("    use super::*;\n\n");
        response.push_str("    #[test]\n");
        response.push_str("    fn test_your_function() {\n");
        response.push_str("        let result = your_function().unwrap();\n");
        response.push_str("        assert!(result.contains(\"Hello\"));\n");
        response.push_str("    }\n");
        response.push_str("}\n");
        response.push_str("```\n\n");

        response.push_str("### 编译与测试\n\n");
        response.push_str("```bash\n");
        response.push_str("cargo check    # 快速检查编译错误\n");
        response.push_str("cargo test    # 运行测试\n");
        response.push_str("cargo build   # 编译\n");
        response.push_str("```\n");

        response
    }

    /// Lua 脚本回复
    fn lua_response(&self, _message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 🌙 Lua 脚本\n\n");
        response.push_str("根据您的请求，我将协助您编写 Lua 脚本。\n\n");

        response.push_str("### Lua 脚本模板\n\n");
        response.push_str("```lua\n");
        response.push_str("-- Lua 沙箱脚本模板\n");
        response.push_str("-- 可用函数：print, tostring, type, pairs, ipairs, table, string, math\n\n");
        response.push_str("function main()\n");
        response.push_str("    -- 在这里实现您的逻辑\n");
        response.push_str("    local result = {\n");
        response.push_str("        status = \"success\",\n");
        response.push_str("        message = \"Hello from Lua sandbox!\"\n");
        response.push_str("    }\n");
        response.push_str("    return result\n");
        response.push_str("end\n\n");
        response.push_str("-- 调用主函数\n");
        response.push_str("local output = main()\n");
        response.push_str("print(output.message)\n");
        response.push_str("```\n\n");

        response.push_str("### 沙箱说明\n\n");
        response.push_str("✅ Lua 沙箱已就绪（`mlua` 引擎，Lua 5.4）\n");
        response.push_str("✅ 支持标准库：table, string, math, json\n");
        response.push_str("✅ 默认禁用：文件 IO、网络访问、OS 命令\n");
        response.push_str("✅ 超时保护：30 秒自动终止\n\n");

        response.push_str("### 执行方式\n\n");
        response.push_str("```bash\n");
        response.push_str("cargo run -- chat  # 启动后进入 Expert 模式执行 Lua\n");
        response.push_str("```\n");

        response
    }

    /// Python 脚本回复
    fn python_response(&self, _message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 🐍 Python 脚本\n\n");
        response.push_str("根据您的请求，我将协助您编写 Python 脚本。\n\n");

        response.push_str("### Python 脚本模板\n\n");
        response.push_str("```python\n");
        response.push_str("# Python 沙箱脚本模板\n\n");
        response.push_str("def main():\n");
        response.push_str("    \"\"\"在这里实现您的业务逻辑\"\"\"\n");
        response.push_str("    result = {\n");
        response.push_str("        \"status\": \"success\",\n");
        response.push_str("        \"message\": \"Hello from Python sandbox!\"\n");
        response.push_str("    }\n");
        response.push_str("    return result\n\n");
        response.push_str("if __name__ == \"__main__\":\n");
        response.push_str("    output = main()\n");
        response.push_str("    print(output)\n");
        response.push_str("```\n\n");

        response.push_str("### 沙箱说明\n\n");
        response.push_str("✅ Python 沙箱已就绪（`pyo3` 引擎，Python 3）\n");
        response.push_str("✅ 支持标准 Python 语法\n");
        response.push_str("✅ 默认禁用：文件 IO、网络访问、系统命令\n");
        response.push_str("✅ 超时保护：30 秒自动终止\n\n");

        response.push_str("### 执行方式\n\n");
        response.push_str("```bash\n");
        response.push_str("cargo run --features python -- chat  # 启动 Python 沙箱\n");
        response.push_str("```\n");

        response
    }

    /// 通用编程回复
    fn general_coding_response(&self, _message: &str) -> String {
        let mut response = String::new();
        response.push_str("## 🛠️ 专家模式\n\n");
        response.push_str("根据您的请求，我将协助您完成编程任务。\n\n");

        response.push_str("### 我支持以下编程任务\n\n");
        response.push_str("| 任务类型 | 关键词 | 能力 |\n");
        response.push_str("|----------|--------|------|\n");
        response.push_str("| 🗄️ **数据库/SQL** | sql, 数据库, 查询 | 生成 SQL 语句、优化查询 |\n");
        response.push_str("| 🔌 **API 调用** | api, 接口 | 调用系统 API、集成接口 |\n");
        response.push_str("| 🦫 **Go 代码** | go, golang | 编写 Go 模块、路由、中间件 |\n");
        response.push_str("| 📜 **TypeScript/JS** | ts, typescript, js | 编写前端/后端 TS 代码 |\n");
        response.push_str("| 🦀 **Rust 代码** | rust, rs | 编写 Rust 模块、Trait 实现 |\n");
        response.push_str("| 🌙 **Lua 脚本** | lua | 编写沙箱脚本（✅ 沙箱可用） |\n");
        response.push_str("| 🐍 **Python 脚本** | python, py | 编写沙箱脚本（✅ 沙箱可用） |\n\n");

        // 注入 Swagger 工具摘要
        if let Some(registry) = &self.swagger_registry {
            let tools = registry.all_tools();
            if !tools.is_empty() {
                response.push_str(&format!(
                    "### 📚 已加载 {} 个系统 API 工具\n\n",
                    tools.len()
                ));
                // 按模块分组展示
                let mut modules: Vec<&str> = tools
                    .iter()
                    .map(|t| t.module.as_str())
                    .collect();
                modules.sort();
                modules.dedup();
                for module in modules {
                    let count = tools.iter().filter(|t| t.module == module).count();
                    response.push_str(&format!("- `{}`: {} 个接口\n", module, count));
                }
                response.push_str("\n");
            }
        }

        response.push_str("### 快速开始\n\n");
        response.push_str("请描述您的具体需求，例如：\n");
        response.push_str("- \"创建一个查询所有用户的 SQL\"\n");
        response.push_str("- \"调用用户模块的列表接口\"\n");
        response.push_str("- \"写一个 Go 的 HTTP 中间件\"\n");
        response.push_str("- \"帮我写一个 Lua 脚本处理数据\"\n");

        response
    }

    /// 构建专家系统提示上下文
    ///
    /// 包含：
    /// - 系统角色定义（专家编程助手）
    /// - Swagger API 工具列表（由 swagger_registry 提供）
    /// - 沙箱执行能力说明
    /// - 输出格式指令
    pub fn build_system_context(&self) -> String {
        let mut context = String::new();
        let i18n = &self.context.i18n;

        // 角色定义
        context.push_str(i18n.expert_role_title());
        context.push_str("\n\n");
        context.push_str(i18n.expert_role_desc());
        context.push('\n');
        context.push_str(i18n.expert_role_1());
        context.push('\n');
        context.push_str(i18n.expert_role_2());
        context.push('\n');
        context.push_str(i18n.expert_role_3());
        context.push('\n');
        context.push_str(i18n.expert_role_4());
        context.push_str("\n\n");

        // 注入 Swagger API 工具定义
        if let Some(registry) = &self.swagger_registry {
            let tools = registry.all_tools();
            if !tools.is_empty() {
                context.push_str(&i18n.expert_available_api_tools(tools.len()));
                context.push_str("\n\n");
                context.push_str(&registry.format_tools_context());
                context.push_str("\n\n");
            }
        } else {
            context.push_str(i18n.expert_swagger_no_tools());
            context.push_str("\n\n");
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
            context.push_str(i18n.expert_sandbox_js());
            context.push('\n');
        }
        #[cfg(not(feature = "javascript"))]
        {
            context.push_str(i18n.expert_sandbox_js_optional());
            context.push('\n');
        }
        context.push_str(i18n.expert_sandbox_security_title());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_no_fs());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_no_net());
        context.push('\n');
        context.push_str(i18n.expert_sandbox_timeout());
        context.push_str("\n\n");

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

    /// 分析用户任务类型
    ///
    /// 根据用户消息中的关键词判断任务类型，支持：
    /// - 数据库/SQL 操作
    /// - API 调用
    /// - Go 代码
    /// - TypeScript/JavaScript 代码
    /// - Rust 代码
    /// - Lua 脚本
    /// - Python 脚本
    /// - 一般编程任务（默认）
    fn analyze_task(&self, message: &str) -> String {
        let msg_lower = message.to_lowercase();
        let i18n = &self.context.i18n;

        if msg_lower.contains("sql")
            || msg_lower.contains("数据库")
            || msg_lower.contains("查询")
            || msg_lower.contains("select")
            || msg_lower.contains("from")
            || msg_lower.contains("table")
        {
            i18n.task_sql().to_string()
        } else if msg_lower.contains("api") || msg_lower.contains("接口") {
            i18n.task_api().to_string()
        } else if msg_lower.contains("go") || msg_lower.contains("golang") {
            i18n.task_go().to_string()
        } else if msg_lower.contains("ts")
            || msg_lower.contains("typescript")
            || msg_lower.contains("js")
        {
            i18n.task_ts().to_string()
        } else if msg_lower.contains("rust") || msg_lower.contains("rs") {
            i18n.task_rust().to_string()
        } else if msg_lower.contains("lua") {
            i18n.task_lua().to_string()
        } else if msg_lower.contains("python") || msg_lower.contains("py") {
            i18n.task_python().to_string()
        } else {
            i18n.task_general().to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::knowledge::KnowledgeBase;
    use crate::memory::tenant::TenantSessionManager;
    use crate::skills::SkillRegistry;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn create_test_agent() -> ExpertAgent {
        use assets_i8n::{I18n, Language};
        let config = AppConfig::default();
        let knowledge = KnowledgeBase::new();
        let tenant_manager = Arc::new(TenantSessionManager::new(PathBuf::from("/tmp/test-tenant")));
        let skill_registry = SkillRegistry::new();
        let context = AgentContext::new(config, knowledge, tenant_manager, skill_registry, I18n::new(Language::ZhCn));
        ExpertAgent::new(context)
    }

    #[test]
    fn test_analyze_task_sql() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("写一个 SQL 查询"), "数据库/SQL 操作");
        assert_eq!(agent.analyze_task("查询数据库"), "数据库/SQL 操作");
        assert_eq!(agent.analyze_task("SELECT * FROM users"), "数据库/SQL 操作");
    }

    #[test]
    fn test_analyze_task_api() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("调用用户接口"), "API 调用");
        assert_eq!(agent.analyze_task("创建一个 API"), "API 调用");
    }

    #[test]
    fn test_analyze_task_go() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("写一个 Go 程序"), "Go 代码");
        assert_eq!(agent.analyze_task("golang 代码"), "Go 代码");
    }

    #[test]
    fn test_analyze_task_ts() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("写 TypeScript 代码"), "TypeScript/JavaScript 代码");
        assert_eq!(agent.analyze_task("js 代码"), "TypeScript/JavaScript 代码");
    }

    #[test]
    fn test_analyze_task_rust() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("写 Rust 模块"), "Rust 代码");
        assert_eq!(agent.analyze_task("rs 代码"), "Rust 代码");
    }

    #[test]
    fn test_analyze_task_lua() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("写一个 lua 脚本"), "Lua 脚本");
    }

    #[test]
    fn test_analyze_task_python() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("python 脚本"), "Python 脚本");
        assert_eq!(agent.analyze_task("py 代码"), "Python 脚本");
    }

    #[test]
    fn test_analyze_task_general() {
        let agent = create_test_agent();
        assert_eq!(agent.analyze_task("帮我写代码"), "一般编程任务");
    }

    #[test]
    fn test_expert_template_sql() {
        let agent = create_test_agent();
        let response = agent.expert_template_response("数据库/SQL 操作", "查询用户表");
        assert!(response.contains("SQL"));
        assert!(response.contains("SELECT"));
    }

    #[test]
    fn test_expert_template_api() {
        let agent = create_test_agent();
        let response = agent.expert_template_response("API 调用", "获取用户列表");
        assert!(response.contains("API"));
    }

    #[test]
    fn test_expert_template_general() {
        let agent = create_test_agent();
        let response = agent.expert_template_response("一般编程任务", "帮我开发");
        assert!(response.contains("专家模式"));
        assert!(response.contains("SQL"));
        assert!(response.contains("Go"));
        assert!(response.contains("Rust"));
    }

    #[test]
    fn test_build_system_context() {
        let agent = create_test_agent();
        let context = agent.build_system_context();
        assert!(context.contains("系统提示词"));
        assert!(context.contains("Expert 专家模式"));
        assert!(context.contains("沙箱"));
    }

    #[tokio::test]
    async fn test_process_message() {
        let agent = create_test_agent();
        let response = agent
            .process_message("test-tenant", "test-session", "写一个 Rust 程序")
            .await;
        assert!(response.content.contains("Rust"));
        assert!(matches!(response.mode, AgentMode::Expert));
    }
}
