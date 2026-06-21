#!/bin/bash
# ============================================================
# Ollama 开发环境入口脚本
# ============================================================
# 功能：在启动 Ollama 服务前预拉取所需模型，确保开发环境就绪
# ============================================================

set -e

# 默认模型列表（与 config.yaml / 项目默认值保持一致）
MODELS="${OLLAMA_MODELS:-qwen2.5:0.5b deepseek-r1:7b}"

# 启动 Ollama 服务（后台运行）
echo "🚀 启动 Ollama 服务..."
ollama serve &
OLLAMA_PID=$!

# 等待服务就绪
echo "⏳ 等待 Ollama 服务就绪..."
until curl -s http://localhost:11434/api/tags > /dev/null 2>&1; do
    sleep 1
done
echo "✅ Ollama 服务已就绪"

# 预拉取模型
for MODEL in $MODELS; do
    echo "📦 检查模型: $MODEL"
    if curl -s "http://localhost:11434/api/show" -d "{\"name\": \"$MODEL\"}" | grep -q "error"; then
        echo "⬇️  拉取模型: $MODEL"
        ollama pull "$MODEL"
        echo "✅ 模型 $MODEL 拉取完成"
    else
        echo "✅ 模型 $MODEL 已存在，跳过"
    fi
done

echo "🎉 所有模型就绪，Ollama 运行中（PID: $OLLAMA_PID）"

# 保持前台运行，捕获信号
trap "kill $OLLAMA_PID; exit 0" SIGTERM SIGINT
wait $OLLAMA_PID
