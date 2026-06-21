//! # 配置管理模块 (Configuration Management)
//!
//! 管理系统运行时的所有配置项，包括：
//! - LLM 模型配置（Chat 模型、Expert 模型）
//! - 服务监听地址
//! - 知识库路径
//! - 技能目录路径
//! - 租户数据存储路径
//!
//! 配置加载优先级：环境变量 > 配置文件 > 默认值

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// LLM 模型配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelConfig {
    /// OpenAI API 兼容的端点地址，如 http://localhost:11434/v1 （Ollama）
    pub api_base: String,
    /// API 密钥（可选，用于 OpenAI/Anthropic 等远程服务）
    pub api_key: Option<String>,
    /// 模型名称，如 "qwen2.5:0.5b"、"deepseek-r1:7b"
    pub model_name: String,
    /// 最大 Token 数
    pub max_tokens: u32,
    /// 温度参数 (0.0 ~ 2.0)
    pub temperature: f32,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            api_base: "http://localhost:8000/v1".to_string(),
            api_key: None,
            model_name: "Qwen/Qwen2.5-VL-3B-Instruct".to_string(),
            max_tokens: 4096,
            temperature: 0.7,
        }
    }
}

/// 服务监听配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    /// HTTP/WS 服务监听地址
    pub listen_addr: String,
    /// 是否启用 CORS
    pub enable_cors: bool,
    /// 允许的跨域来源
    pub allowed_origins: Vec<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen_addr: "127.0.0.1:8080".to_string(),
            enable_cors: true,
            allowed_origins: vec!["*".to_string()],
        }
    }
}

/// 知识库配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KnowledgeConfig {
    /// 系统说明文档路径 (system.md)
    pub system_doc_path: PathBuf,
    /// 用户使用说明路径 (user.md)
    pub user_doc_path: PathBuf,
    /// Swagger/OpenAPI 文档目录，存放各模块的 swagger.json/yaml
    pub swagger_dir: PathBuf,
}

impl Default for KnowledgeConfig {
    fn default() -> Self {
        Self {
            system_doc_path: PathBuf::from("docs/system.md"),
            user_doc_path: PathBuf::from("docs/user.md"),
            swagger_dir: PathBuf::from("docs/swagger"),
        }
    }
}

/// 技能系统配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SkillsConfig {
    /// 系统技能目录（内置技能）
    pub system_skills_dir: PathBuf,
    /// 用户技能目录（自定义/蒸馏技能）
    pub user_skills_dir: PathBuf,
    /// 本地技能注册表目录（local_skill_registry 服务根目录）
    ///
    /// 默认为项目根下的 `.skill_registry`，存放技能定义文件、
    /// 脚本文件和注册索引。可通过环境变量 `AGENT_SKILLS_REGISTRY_DIR` 覆盖。
    pub local_registry_dir: PathBuf,
}

impl Default for SkillsConfig {
    fn default() -> Self {
        Self {
            system_skills_dir: PathBuf::from("skills/system"),
            user_skills_dir: PathBuf::from("skills/user"),
            local_registry_dir: PathBuf::from(".skill_registry"),
        }
    }
}

/// 租户存储配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TenantConfig {
    /// 租户数据存储根目录
    pub data_dir: PathBuf,
}

impl Default for TenantConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from("data/tenants"),
        }
    }
}

/// 沙箱执行配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SandboxConfig {
    /// 沙箱脚本超时时间（秒）
    pub script_timeout_seconds: u64,
    /// 是否启用网络访问
    pub enable_network: bool,
    /// 沙箱临时目录
    pub temp_dir: PathBuf,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            script_timeout_seconds: 30,
            enable_network: false,
            temp_dir: PathBuf::from("/tmp/agent-sandbox"),
        }
    }
}

/// Web UI 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WebConfig {
    /// 前端静态文件目录
    pub static_dir: PathBuf,
    /// 是否启用 Web UI
    pub enabled: bool,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            static_dir: PathBuf::from("web"),
            enabled: true,
        }
    }
}

/// 系统全局配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 聊天/引导模型配置（轻量级，用于意图识别和对话）
    pub chat_model: ModelConfig,
    /// 专家模型配置（重量级，用于代码生成和复杂推理）
    pub expert_model: ModelConfig,
    /// 服务监听配置
    pub server: ServerConfig,
    /// Web UI 配置
    pub web: WebConfig,
    /// 知识库配置
    pub knowledge: KnowledgeConfig,
    /// 技能系统配置
    pub skills: SkillsConfig,
    /// 租户存储配置
    pub tenant: TenantConfig,
    /// 沙箱执行配置
    pub sandbox: SandboxConfig,
    /// 数据存储根目录
    pub data_dir: PathBuf,
    /// 日志级别 (trace, debug, info, warn, error)
    pub log_level: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            chat_model: ModelConfig {
                model_name: "Qwen/Qwen2.5-VL-3B-Instruct".to_string(),
                temperature: 0.7,
                ..Default::default()
            },
            expert_model: ModelConfig {
                model_name: "Qwen/Qwen2.5-VL-3B-Instruct".to_string(),
                temperature: 0.3,
                max_tokens: 8192,
                ..Default::default()
            },
            server: ServerConfig::default(),
            web: WebConfig::default(),
            knowledge: KnowledgeConfig::default(),
            skills: SkillsConfig::default(),
            tenant: TenantConfig::default(),
            sandbox: SandboxConfig::default(),
            data_dir: PathBuf::from("data"),
            log_level: "info".to_string(),
        }
    }
}

impl AppConfig {
    /// 从默认配置或配置文件加载
    ///
    /// 加载优先级：环境变量 > 配置文件 > 默认值
    /// 1. 尝试读取当前目录下的 `config.yaml`
    /// 2. 如果存在则解析并合并到默认配置
    /// 3. 环境变量覆盖所有配置项
    pub fn load() -> anyhow::Result<Self> {
        let mut config = AppConfig::default();

        // 1. 尝试读取 config.yaml 配置文件
        let config_path = PathBuf::from("config.yaml");
        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)
                .map_err(|e| anyhow::anyhow!("无法读取配置文件 config.yaml: {}", e))?;
            let file_config: AppConfig = serde_yaml::from_str(&content)
                .map_err(|e| anyhow::anyhow!("解析配置文件 config.yaml 失败: {}", e))?;
            config = file_config;
        }

        // 2. 环境变量覆盖（优先级最高）
        config.apply_env_overrides();

        Ok(config)
    }

    /// 从指定路径的 YAML 配置文件加载
    pub fn from_file(path: &str) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("无法读取配置文件 {}: {}", path, e))?;
        let mut config: AppConfig = serde_yaml::from_str(&content)
            .map_err(|e| anyhow::anyhow!("解析配置文件 {} 失败: {}", path, e))?;
        config.apply_env_overrides();
        Ok(config)
    }

    /// 应用环境变量覆盖
    ///
    /// 支持的环境变量格式：AGENT_<SECTION>_<KEY>
    /// 例如:
    /// - AGENT_CHAT_MODEL_API_BASE — 覆盖 chat_model.api_base
    /// - AGENT_EXPERT_MODEL_MODEL_NAME — 覆盖 expert_model.model_name
    /// - AGENT_SERVER_LISTEN_ADDR — 覆盖 server.listen_addr
    /// - AGENT_LOG_LEVEL — 覆盖 log_level
    fn apply_env_overrides(&mut self) {
        use std::env::var;

        // Chat 模型配置
        if let Ok(v) = var("AGENT_CHAT_MODEL_API_BASE") { self.chat_model.api_base = v; }
        if let Ok(v) = var("AGENT_CHAT_MODEL_API_KEY") { self.chat_model.api_key = Some(v); }
        if let Ok(v) = var("AGENT_CHAT_MODEL_MODEL_NAME") { self.chat_model.model_name = v; }
        if let Ok(v) = var("AGENT_CHAT_MODEL_MAX_TOKENS") { if let Ok(n) = v.parse() { self.chat_model.max_tokens = n; } }
        if let Ok(v) = var("AGENT_CHAT_MODEL_TEMPERATURE") { if let Ok(f) = v.parse() { self.chat_model.temperature = f; } }

        // Expert 模型配置
        if let Ok(v) = var("AGENT_EXPERT_MODEL_API_BASE") { self.expert_model.api_base = v; }
        if let Ok(v) = var("AGENT_EXPERT_MODEL_API_KEY") { self.expert_model.api_key = Some(v); }
        if let Ok(v) = var("AGENT_EXPERT_MODEL_MODEL_NAME") { self.expert_model.model_name = v; }
        if let Ok(v) = var("AGENT_EXPERT_MODEL_MAX_TOKENS") { if let Ok(n) = v.parse() { self.expert_model.max_tokens = n; } }
        if let Ok(v) = var("AGENT_EXPERT_MODEL_TEMPERATURE") { if let Ok(f) = v.parse() { self.expert_model.temperature = f; } }

        // 服务配置
        if let Ok(v) = var("AGENT_SERVER_LISTEN_ADDR") { self.server.listen_addr = v; }
        if let Ok(v) = var("AGENT_SERVER_ENABLE_CORS") { if let Ok(b) = v.parse() { self.server.enable_cors = b; } }

        // 路径配置
        if let Ok(v) = var("AGENT_KNOWLEDGE_SYSTEM_DOC") { self.knowledge.system_doc_path = PathBuf::from(v); }
        if let Ok(v) = var("AGENT_KNOWLEDGE_USER_DOC") { self.knowledge.user_doc_path = PathBuf::from(v); }
        if let Ok(v) = var("AGENT_KNOWLEDGE_SWAGGER_DIR") { self.knowledge.swagger_dir = PathBuf::from(v); }
        if let Ok(v) = var("AGENT_SKILLS_SYSTEM_DIR") { self.skills.system_skills_dir = PathBuf::from(v); }
        if let Ok(v) = var("AGENT_SKILLS_USER_DIR") { self.skills.user_skills_dir = PathBuf::from(v); }
        if let Ok(v) = var("AGENT_SKILLS_REGISTRY_DIR") { self.skills.local_registry_dir = PathBuf::from(v); }
        if let Ok(v) = var("AGENT_TENANT_DATA_DIR") { self.tenant.data_dir = PathBuf::from(v); }

        // 沙箱配置
        if let Ok(v) = var("AGENT_SANDBOX_TIMEOUT") { if let Ok(n) = v.parse() { self.sandbox.script_timeout_seconds = n; } }
        if let Ok(v) = var("AGENT_SANDBOX_ENABLE_NETWORK") { if let Ok(b) = v.parse() { self.sandbox.enable_network = b; } }

        // 日志级别
        if let Ok(v) = var("AGENT_LOG_LEVEL") { self.log_level = v; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = AppConfig::default();
        assert_eq!(config.chat_model.model_name, "Qwen/Qwen2.5-VL-3B-Instruct");
        assert_eq!(config.expert_model.model_name, "Qwen/Qwen2.5-VL-3B-Instruct");
        assert_eq!(config.server.listen_addr, "127.0.0.1:8080");
        assert_eq!(config.sandbox.script_timeout_seconds, 30);
        assert!(!config.sandbox.enable_network);
    }

    #[test]
    fn test_model_config_defaults() {
        let model = ModelConfig::default();
        assert_eq!(model.api_base, "http://localhost:8000/v1");
        assert_eq!(model.max_tokens, 4096);
        assert!((model.temperature - 0.7).abs() < f32::EPSILON);
    }

    #[test]
    fn test_config_from_yaml() {
        let yaml = r#"
chat_model:
  api_base: "http://custom:8080/v1"
  model_name: "gpt-4"
  max_tokens: 2048
  temperature: 0.5

server:
  listen_addr: "0.0.0.0:9090"
"#;

        let config: AppConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.chat_model.api_base, "http://custom:8080/v1");
        assert_eq!(config.chat_model.model_name, "gpt-4");
        assert_eq!(config.chat_model.max_tokens, 2048);
        assert!((config.chat_model.temperature - 0.5).abs() < f32::EPSILON);
        assert_eq!(config.server.listen_addr, "0.0.0.0:9090");
        // 未指定的字段应保持默认值
        assert_eq!(config.server.enable_cors, true);
        assert_eq!(config.expert_model.model_name, "Qwen/Qwen2.5-VL-3B-Instruct");
    }
}
