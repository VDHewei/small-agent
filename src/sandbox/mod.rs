//! # 多语言沙箱执行模块 (Sandbox)
//!
//! 提供安全的脚本执行环境，支持：
//! - Lua (mlua) — 默认启用，轻量高效
//! - Python (pyo3) — 可选，通过 feature gate 控制
//! - JavaScript (rquickjs/QuickJS) — 可选，~400KB 轻量嵌入 [✔️ 已确认]
//!
//! 所有脚本在受限沙箱中执行，默认无网络/文件系统访问权限。
//!
//! [✔️ 已确认] JS 沙箱引擎选用 rquickjs (QuickJS)，替代原计划的 deno_core

#[cfg(feature = "lua")]
pub mod lua;

#[cfg(feature = "python")]
pub mod python;

#[cfg(feature = "javascript")]
pub mod javascript;

use serde::{Deserialize, Serialize};

/// 沙箱脚本执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptResult {
    /// 是否执行成功
    pub success: bool,
    /// 标准输出内容
    pub stdout: String,
    /// 错误信息（若有）
    pub error: Option<String>,
    /// 执行耗时（秒）
    pub duration_secs: f64,
}

impl ScriptResult {
    /// 创建成功结果
    pub fn success(stdout: impl Into<String>, duration_secs: f64) -> Self {
        Self {
            success: true,
            stdout: stdout.into(),
            error: None,
            duration_secs,
        }
    }

    /// 创建失败结果
    pub fn error(error: impl Into<String>, duration_secs: f64) -> Self {
        Self {
            success: false,
            stdout: String::new(),
            error: Some(error.into()),
            duration_secs,
        }
    }
}

/// 沙箱配置
#[derive(Debug, Clone)]
pub struct SandboxConfig {
    /// 脚本执行超时时间（秒）
    pub timeout_seconds: u64,
    /// 是否允许网络访问
    pub enable_network: bool,
    /// 临时文件目录
    pub temp_dir: String,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            timeout_seconds: 30,
            enable_network: false,
            temp_dir: "/tmp/agent-sandbox".to_string(),
        }
    }
}

/// 沙箱执行器 Trait
///
/// 每种语言沙箱都实现此 Trait，提供统一的执行接口。
pub trait SandboxExecutor {
    /// 执行脚本代码
    ///
    /// # 参数
    /// * `code` — 要执行的脚本源代码
    /// * `config` — 沙箱配置
    fn execute(&self, code: &str, config: &SandboxConfig) -> ScriptResult;

    /// 执行脚本文件
    ///
    /// # 参数
    /// * `path` — 脚本文件路径
    /// * `config` — 沙箱配置
    fn execute_file(&self, path: &str, config: &SandboxConfig) -> ScriptResult {
        match std::fs::read_to_string(path) {
            Ok(code) => self.execute(&code, config),
            Err(e) => ScriptResult::error(format!("无法读取脚本文件 {}: {}", path, e), 0.0),
        }
    }
}

/// 获取脚本语言对应的文件扩展名
pub fn script_extension(lang: &str) -> Option<&'static str> {
    match lang.to_lowercase().as_str() {
        "lua" => Some("lua"),
        "python" | "py" => Some("py"),
        "javascript" | "js" => Some("js"),
        "typescript" | "ts" => Some("ts"),
        _ => None,
    }
}
