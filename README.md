# Small Agent

**智能系统集成 AI Agent** — 基于 Rust 的高性能、低延迟、多租户 AI Agent 系统。

支持 CLI 终端交互和 HTTP/WebSocket 服务两种运行模式，集成系统文档、Swagger 接口、多语言沙箱脚本扩展和多端 UI 交互。

---

## 特性

- 🤖 **双模式 Agent**: Chat（对话引导） + Expert（编程/API 调用）
- 🔌 **多语言沙箱**: Lua (mlua) · Python (pyo3) · JavaScript (rquickjs/QuickJS)
- 🧠 **LLM 双引擎**: 小模型意图识别（Qwen2.5:0.5b）+ 大模型深度推理（DeepSeek-R1:7B/Qwen3-8B-Coder）
- 🏢 **多租户**: 租户隔离的会话管理 + 记忆蒸馏
- 📚 **知识库**: system.md/user.md + Swagger/OpenAPI 自动解析
- ⚡ **快捷技能**: `/` 命令系统 + 自动技能蒸馏
- 🌐 **双端交互**: CLI 终端 + HTTP REST API + WebSocket 实时通信

---

## 快速开始

### 前提条件

- [Rust](https://www.rust-lang.org/) 1.80+
- [Ollama](https://ollama.ai/)（可选，用于 LLM 集成）

### 安装

```bash
git clone https://github.com/your/small-agent.git
cd small-agent

# 初始化系统（创建目录结构和默认配置）
cargo run -- init
```

### 运行

```bash
# 终端交互模式（默认启用 Lua 沙箱）
cargo run -- chat

# 启动 HTTP/WS 服务
cargo run -- serve

# 带 LLM 支持启动
cargo run --features llm -- chat

# 启用全部特性（JS 沙箱 + Python 沙箱 + LLM）
cargo run --features "llm,javascript,python" -- chat
```

---

## 功能门控

| Feature | 依赖 | 默认 | 说明 |
|---------|------|------|------|
| `lua` | `mlua` | ✅ | Lua 5.4 沙箱（轻量，~2MB） |
| `python` | `pyo3` | ❌ | Python 3 沙箱（需系统安装 Python3 dev） |
| `javascript` | `rquickjs` | ❌ | JS/TS 沙箱（QuickJS，~400KB） [✔️ 已确认] |
| `llm` | `rig` | ❌ | LLM 集成（Ollama/OpenAI/Anthropic） [✔️ 已确认] |
| `llm-voice` | `whisper-rs` | ❌ | 语音输入支持 |
| `llm-vision` | `base64, image` | ❌ | 图片/OCR 输入支持 |

---

## 配置

系统通过 `config.yaml` 和环境变量配置。默认配置：

```yaml
chat_model:
  api_base: "http://localhost:11434/v1"
  model_name: "qwen2.5:0.5b"
  max_tokens: 4096
  temperature: 0.7

expert_model:
  api_base: "http://localhost:11434/v1"
  model_name: "deepseek-r1:7b"
  max_tokens: 8192
  temperature: 0.3

server:
  listen_addr: "127.0.0.1:8080"

knowledge:
  system_doc_path: "docs/system.md"
  user_doc_path: "docs/user.md"
  swagger_dir: "docs/swagger"
```

环境变量覆盖（优先级最高）：`AGENT_CHAT_MODEL_API_BASE`, `AGENT_EXPERT_MODEL_MODEL_NAME` 等。

---

## 架构

```
用户输入 (CLI / HTTP / WebSocket)
        │
        ▼
┌───────────────────┐     ┌─────────────────────┐
│  Chat Agent        │     │  Expert Agent        │
│  (小模型+模板引擎)  │ ──→ │  (大模型+Swagger工具) │
│  · 对话引导/教学    │     │  · 代码生成          │
│  · 知识库问答       │     │  · API 调用          │
│  · UI 控制指令      │     │  · 沙箱脚本执行      │
└────────┬──────────┘     └──────────┬──────────┘
         │                           │
         ▼                           ▼
┌──────────────────────────────────────────────┐
│               LLM 抽象层 (rig)                 │
│    Ollama Provider / OpenAI Compat Provider   │
└──────────────────────┬───────────────────────┘
                       │
         ┌─────────────┴─────────────┐
         ▼                           ▼
┌────────────────┐    ┌─────────────────────────┐
│ 知识库 + Swagger│    │ 多语言沙箱 (Lua/Py/JS)    │
└────────────────┘    └─────────────────────────┘
```

---

## 项目结构

```
src/
├── main.rs           # 入口（CLI 解析、组件初始化）
├── agent/
│   ├── mod.rs        # AgentContext、AgentResponse、UiAction
│   ├── chat.rs       # ChatAgent — 对话引导模式
│   └── expert.rs     # ExpertAgent — 专家编程模式
├── config/
│   └── mod.rs        # AppConfig + 子配置
├── knowledge/
│   ├── mod.rs        # KnowledgeBase — 知识库
│   └── swagger.rs    # SwaggerRegistry — Swagger/OpenAPI 解析
├── llm/              # [✏️ 新版] LLM 集成模块
│   ├── mod.rs        # LlmProvider trait、核心类型
│   ├── provider.rs   # Ollama / OpenAI Compat Provider
│   ├── chat.rs       # ChatEngine — 小模型引擎
│   ├── expert.rs     # ExpertEngine — 大模型引擎
│   └── prompt.rs     # PromptBuilder — 统一 Prompt 构建
├── memory/
│   └── tenant.rs     # TenantSessionManager — 多租户会话/技能
├── sandbox/
│   ├── mod.rs        # SandboxExecutor trait
│   ├── lua.rs        # Lua 沙箱 (mlua)
│   ├── python.rs     # Python 沙箱 (pyo3)
│   └── javascript.rs # [✏️ 新版] JavaScript 沙箱 (rquickjs/QuickJS)
├── server/
│   └── mod.rs        # Axum HTTP/WS 服务
└── skills/
    └── mod.rs        # SkillRegistry — 技能注册表
```

---

## 已确认的技术选型

| 组件 | 选型 | 说明 |
|------|------|------|
| **LLM 框架** | `rig` v0.39 | 原生支持 Ollama / OpenAI / Anthropic [✔️] |
| **JS 沙箱** | `rquickjs` (QuickJS) | ~400KB，~100% ES2025，替代 deno_core [✔️] |
| **Chat 模型** | Qwen2.5:0.5b | 轻量 ~400MB，低延迟 |
| **Expert 模型** | DeepSeek-R1:7B ↔ Qwen3-8B-Coder | 可配置切换 |

---

## 许可证

MIT
