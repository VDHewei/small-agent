# Docker 开发/测试环境

## 架构说明

```
┌──────────────────────────────────────────────────────────┐
│                     宿主机 (Host)                         │
│                                                          │
│   ┌──────────────────────────┐  ┌─────────────────────┐  │
│   │  small-agent (Rust)      │  │  vLLM (容器)         │  │
│   │                          │  │                      │  │
│   │  config:                 │  │  Port 8000           │  │
│   │  chat_model:             │◄─┤  ─────────────────── │  │
│   │    api_base: localhost:8000/v1 │  Model:            │  │
│   │    model: Qwen2.5-VL-3B  │  │  Qwen2.5-VL-3B      │  │
│   │                          │  │  (多模态, 支持图片)   │  │
│   │  expert_model:           │  │                      │  │
│   │    model: Qwen2.5-VL-3B  │  │  Volume: hf_cache    │  │
│   └──────────────────────────┘  └─────────────────────┘  │
└──────────────────────────────────────────────────────────┘
```

项目本身在**宿主机**上以原生 Rust 进程运行，仅将 LLM 推理引擎（vLLM）放入容器。
这样做的好处是开发调试方便，无容器嵌套开销。

**为什么选择 vLLM 而非 Ollama？**
| 特性 | vLLM | Ollama |
|------|------|--------|
| 多模态模型 | ✅ 原生支持 (Qwen-VL, LLaVA, InternVL) | ⚠️ 有限支持 |
| OpenAI 兼容 API | ✅ 完整实现 | ⚠️ 部分兼容 |
| 推理性能 | ✅ PagedAttention, continuous batching | ❌ 无 |
| 模型格式 | ✅ HuggingFace 直接加载 | ⚠️ 需专用格式 |
| 生产部署 | ✅ 广泛用于生产 | ❌ 更适合个人使用 |

---

## 快速开始

### 前提条件

- Docker & Docker Compose（v2.20+）
- NVIDIA GPU + NVIDIA Container Toolkit（**推荐**，vLLM 需要 GPU 推理）

  ```bash
  # 安装 NVIDIA Container Toolkit
  sudo apt install nvidia-container-toolkit
  sudo systemctl restart docker
  ```

- 如果没有 GPU，vLLM 也可用 CPU 模式（速度较慢）：
  见下方的「无 GPU 环境」章节。

### 启动服务

```bash
# 1. 启动 vLLM（自动下载并加载 Qwen2.5-VL-3B-Instruct）
docker compose up -d

# 2. 查看加载进度（首次需要下载模型，约 5-10 分钟）
docker compose logs -f

# 3. 确认服务就绪
curl http://localhost:8000/health

# 4. 查看可用模型
curl http://localhost:8000/v1/models

# 5. 测试推理
curl http://localhost:8000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "Qwen/Qwen2.5-VL-3B-Instruct",
    "messages": [{"role": "user", "content": "Hello!"}],
    "stream": false
  }'

# 6. 在项目根目录运行 Agent
cargo run
```

> **首次启动**自动从 HuggingFace 下载 `Qwen/Qwen2.5-VL-3B-Instruct`（约 3.5GB），
> 请确保网络通畅。国内用户可设置镜像加速（见环境变量章节）。

---

## 测试多模态能力

vLLM 支持视觉问答。通过 Agent 配置使用多模态模型后，可以发送图片进行问答：

```bash
# 直接测试 vLLM 的多模态能力
curl http://localhost:8000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "Qwen/Qwen2.5-VL-3B-Instruct",
    "messages": [
      {"role": "user", "content": [
        {"type": "image_url", "image_url": {"url": "https://example.com/photo.jpg"}},
        {"type": "text", "text": "请描述这张图片"}
      ]}
    ],
    "max_tokens": 512
  }'
```

> 注意：Agent 应用本身的多模态图片输入功能需要在 Rust 代码中额外实现，
> 当前基础设施（vLLM）已就绪，后续可以在此基础上开发视觉能力。

---

## 环境变量

| 变量 | 默认值 | 说明 |
|---|---|---|
| `VLLM_MODEL` | `Qwen/Qwen2.5-VL-3B-Instruct` | vLLM 加载的 HuggingFace 模型 ID |
| `HF_ENDPOINT` | `https://huggingface.co` | HuggingFace 镜像（国内设为 `https://hf-mirror.com`） |
| `VLLM_ARGS` | （见 docker-compose.yaml） | vLLM 额外启动参数 |

自定义模型示例：

```bash
VLLM_MODEL="Qwen/Qwen2.5-VL-7B-Instruct" docker compose up -d
```

国内用户使用镜像加速：

```bash
HF_ENDPOINT="https://hf-mirror.com" docker compose up -d
```

---

## 无 GPU 环境

如果没有 NVIDIA GPU，可用 CPU 模式运行（速度较慢，适合轻量测试）：

```bash
# 临时切换为 CPU 模式
VLLM_ARGS="--host 0.0.0.0 --port 8000 --dtype float32 --device cpu --disable-api-key-check" docker compose up -d
```

或者编辑 `docker-compose.yaml`，注释掉 `deploy.resources.reservations.devices` 段落，
并在 `VLLM_ARGS` 中加入 `--device cpu`。

---

## 管理模型

vLLM 通过 HuggingFace 模型 ID 直接加载：

```bash
# 查看当前加载的模型
curl http://localhost:8000/v1/models

# 更换模型（需重启容器）
# 编辑环境变量或修改 docker-compose.yaml 中的 VLLM_MODEL
docker compose down
VLLM_MODEL="Qwen/Qwen2.5-7B-Instruct" docker compose up -d
```

---

## 与项目配置的对应关系

项目 `src/config/mod.rs` 中的默认配置与 Docker Compose 完全匹配：

```yaml
# config.yaml（项目根目录）
chat_model:
  api_base: "http://localhost:8000/v1"        # ← Docker 暴露的端口
  model_name: "Qwen/Qwen2.5-VL-3B-Instruct"   # ← 多模态模型
expert_model:
  api_base: "http://localhost:8000/v1"
  model_name: "Qwen/Qwen2.5-VL-3B-Instruct"   # ← 与 Chat 同模型，不同温度/提示词
```

如需使用远程模型（如 OpenAI GPT-4V），只需修改 `config.yaml` 中的 `api_base` 和 `api_key`，
无需启动 Docker。

---

## 切换回 Ollama

如果仍需要使用 Ollama（例如测试某些特定模型），项目保留了 Ollama 配置：

```bash
# 停止 vLLM
docker compose down

# 使用 Ollama 配置启动
docker compose -f docker-compose.ollama.yaml up -d

# 恢复 vLLM
docker compose -f docker-compose.ollama.yaml down
docker compose up -d
```

---

## 常见问题

**Q: 启动后 `curl http://localhost:8000/health` 连接失败？**
A: 首次启动正在下载模型（~3.5GB），等待 5-10 分钟再试。查看日志：`docker compose logs -f`。

**Q: 如何清理缓存重新下载模型？**
A: `docker compose down -v` 会删除 HuggingFace 模型缓存卷，下次启动会重新下载。

**Q: 显存不足怎么办？**
A: 尝试更小的模型，如 `Qwen/Qwen2.5-VL-3B-Instruct`（已设为默认）。
   或调整 `VLLM_ARGS` 中的 `--gpu-memory-utilization` 为更小的值（如 0.6）。

**Q: 如何更换其他模型？**
A: 设置环境变量 `VLLM_MODEL` 为任意 HuggingFace 上的模型 ID。
   例如：`VLLM_MODEL="lmms-lab/LLaVA-NeXT-Video-7B"`。
