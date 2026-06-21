# Small Agent

**Intelligent System AI Agent** — A high-performance, low-latency, multi-tenant AI Agent system built with Rust.

Supports both CLI terminal interaction and HTTP/WebSocket service modes, integrating system documentation, Swagger APIs, multi-language sandbox scripting, and multi-client UI interactions.

---

## Features

- 🤖 **Dual-mode Agent**: Chat (dialogue guidance) + Expert (coding/API calls)
- 🔌 **Multi-language Sandbox**: Lua (mlua) · Python (pyo3) · JavaScript (rquickjs/QuickJS)
- 🧠 **Dual LLM Engine**: Small model intent recognition (Qwen2.5:0.5b) + Large model deep reasoning (DeepSeek-R1:7B/Qwen3-8B-Coder)
- 🏢 **Multi-tenant**: Tenant-isolated session management + memory distillation
- 📚 **Knowledge Base**: system.md/user.md + Swagger/OpenAPI auto-parsing
- ⚡ **Quick Skills**: `/` command system + automatic skill distillation
- 🌐 **Dual-end Interaction**: CLI terminal + HTTP REST API + WebSocket real-time communication

---

## Quick Start

### Prerequisites

- [Rust](https://www.rust-lang.org/) 1.80+
- [Ollama](https://ollama.ai/) (optional, for LLM integration)

### Setup

```bash
git clone https://github.com/your/small-agent.git
cd small-agent

# Initialize system (create directory structure and default config)
cargo run -- init
```

### Run

```bash
# Terminal interactive mode (Lua sandbox enabled by default)
cargo run -- chat

# Start HTTP/WS service
cargo run -- serve

# Launch with LLM support
cargo run --features llm -- chat

# Enable all features (JS sandbox + Python sandbox + LLM)
cargo run --features "llm,javascript,python" -- chat
```

---

## Feature Gates

| Feature | Dependency | Default | Description |
|---------|-----------|---------|-------------|
| `lua` | `mlua` | ✅ | Lua 5.4 sandbox (lightweight, ~2MB) |
| `python` | `pyo3` | ❌ | Python 3 sandbox (requires system Python3 dev) |
| `javascript` | `rquickjs` | ❌ | JS/TS sandbox (QuickJS, ~400KB) [✔️ Confirmed] |
| `llm` | `rig` | ❌ | LLM integration (Ollama/OpenAI/Anthropic) [✔️ Confirmed] |
| `llm-voice` | `whisper-rs` | ❌ | Voice input support |
| `llm-vision` | `base64, image` | ❌ | Image/OCR input support |

---

## Configuration

Configure via `config.yaml` and environment variables (highest priority):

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

Environment variables: `AGENT_CHAT_MODEL_API_BASE`, `AGENT_EXPERT_MODEL_MODEL_NAME`, etc.

---

## Architecture

```
User Input (CLI / HTTP / WebSocket)
        │
        ▼
┌───────────────────┐     ┌─────────────────────┐
│  Chat Agent        │     │  Expert Agent        │
│  (Small LLM+Template)├───→│  (Large LLM+Swagger) │
│  · Dialogue/Guide   │     │  · Code Generation   │
│  · Knowledge Q&A    │     │  · API Calls         │
│  · UI Control       │     │  · Sandbox Scripts   │
└────────┬──────────┘     └──────────┬──────────┘
         │                           │
         ▼                           ▼
┌──────────────────────────────────────────────┐
│            LLM Abstraction Layer (rig)        │
│    Ollama Provider / OpenAI Compat Provider   │
└──────────────────────┬───────────────────────┘
                       │
         ┌─────────────┴─────────────┐
         ▼                           ▼
┌────────────────┐    ┌─────────────────────────┐
│ Knowledge+Swagger│   │  Sandbox (Lua/Py/JS)    │
└────────────────┘    └─────────────────────────┘
```

---

## Project Structure

```
src/
├── main.rs           # Entry point (CLI parsing, component init)
├── agent/
│   ├── mod.rs        # AgentContext, AgentResponse, UiAction
│   ├── chat.rs       # ChatAgent — dialogue guidance mode
│   └── expert.rs     # ExpertAgent — expert programming mode
├── config/
│   └── mod.rs        # AppConfig + sub-configs
├── knowledge/
│   ├── mod.rs        # KnowledgeBase
│   └── swagger.rs    # SwaggerRegistry — Swagger/OpenAPI parser
├── llm/              # [✏️ NEW] LLM Integration module
│   ├── mod.rs        # LlmProvider trait, core types
│   ├── provider.rs   # Ollama / OpenAI Compat Provider
│   ├── chat.rs       # ChatEngine — small model engine
│   ├── expert.rs     # ExpertEngine — large model engine
│   └── prompt.rs     # PromptBuilder — unified prompt builder
├── memory/
│   └── tenant.rs     # TenantSessionManager — multi-tenant sessions
├── sandbox/
│   ├── mod.rs        # SandboxExecutor trait
│   ├── lua.rs        # Lua sandbox (mlua)
│   ├── python.rs     # Python sandbox (pyo3)
│   └── javascript.rs # [✏️ NEW] JavaScript sandbox (rquickjs/QuickJS)
├── server/
│   └── mod.rs        # Axum HTTP/WS service
└── skills/
    └── mod.rs        # SkillRegistry — skill registry
```

---

## Confirmed Technology Choices

| Component | Choice | Description |
|-----------|--------|-------------|
| **LLM Framework** | `rig` v0.39 | Native Ollama/OpenAI/Anthropic support [✔️] |
| **JS Sandbox** | `rquickjs` (QuickJS) | ~400KB, ~100% ES2025, replaces deno_core [✔️] |
| **Chat Model** | Qwen2.5:0.5b | Lightweight ~400MB, low latency |
| **Expert Model** | DeepSeek-R1:7B ↔ Qwen3-8B-Coder | Configurable switching |

---

## License

MIT
