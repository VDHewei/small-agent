# System Agent — 用户使用说明

## 快速开始

### 1. 初始化系统

```bash
cargo run -- init
```

此命令将创建必要的目录结构：
- `data/tenants/` — 租户数据存储
- `docs/swagger/` — Swagger 接口文档目录
- `skills/system/` — 系统技能目录
- `skills/user/` — 用户自定义技能目录
- `config.yaml` — 默认配置文件

### 2. CLI 交互模式

```bash
# 启动 CLI 聊天模式
cargo run -- chat
```

#### 内部命令

| 命令 | 功能 |
|------|------|
| `/chat` | 切换到 Chat 对话模式 |
| `/expert` | 切换到 Expert 专家模式 |
| `/help` | 显示帮助信息 |
| `/exit` | 退出程序 |

### 3. HTTP 服务模式

```bash
# 启动 HTTP/WebSocket 服务（默认端口 8080）
cargo run -- serve

# 指定监听地址
cargo run -- serve --listen 0.0.0.0:8080

# 使用配置文件
cargo run -- serve --listen 127.0.0.1:8080 --config my-config.yaml
```

#### API 接口

**健康检查**
```http
GET /api/v1/health
```

**聊天接口**
```http
POST /api/v1/agent/chat
Content-Type: application/json

{
    "message": "你好，请帮助我了解系统功能",
    "tenant_id": "default",
    "user_id": "anonymous",
    "mode": "chat"
}
```

## 配置说明

配置文件 `config.yaml` 支持以下配置项：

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
  enable_cors: true
```

## 技能系统

### 创建自定义技能

在 `skills/user/` 目录下创建 JSON 文件：

```json
{
    "id": "my_skill",
    "name": "/my_command",
    "display_name": "我的命令",
    "description": "执行自定义操作",
    "version": "1.0.0",
    "trigger": ["关键词1", "关键词2"],
    "script": "scripts/my_script.lua",
    "script_lang": "lua",
    "is_favorite": false
}
```

### 常用技能标记

技能可以通过设置 `is_favorite: true` 标记为常用。
常用技能在输入 `/` 时优先提示。
