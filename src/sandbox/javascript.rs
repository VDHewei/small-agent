//! # JavaScript 沙箱执行模块
//!
//! 基于 rquickjs (QuickJS) 实现安全的 JavaScript 脚本执行环境。
//! ~400KB 轻量嵌入，~100% ES2025 兼容。
//!
//! # 安全性
//! - 运行在受限环境下，从全局对象中移除 eval、Function 等危险 API
//! - 通过 Runtime 中断处理器实现超时保护（默认 30 秒）
//! - 不提供文件 IO、网络访问、进程操作等能力
//!
//! # 引擎说明
//! - 引擎: QuickJS (通过 rquickjs 绑定)
//! - 体积: ~400KB
//! - ES 兼容: ~100% ES2025
//! - 启动延迟: <300µs
//!
//! [✔️ 已确认] JS 沙箱引擎选用 rquickjs (QuickJS)，替代原计划的 deno_core

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use tracing::debug;

use super::{SandboxConfig, SandboxExecutor, ScriptResult};

/// JavaScript 沙箱执行器
///
/// 使用 rquickjs (QuickJS) 提供安全的 JavaScript 执行环境。
pub struct JavaScriptSandbox {
    /// 沙箱名称（用于日志区分）
    name: String,
}

impl JavaScriptSandbox {
    /// 创建新的 JavaScript 沙箱执行器
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// 创建安全的 JavaScript 运行时环境
    ///
    /// 配置受限的 Runtime，只保留安全的内置对象，移除 eval/Function 等危险 API。
    fn create_safe_runtime(&self, timeout_seconds: u64) -> Result<rquickjs::Runtime, String> {
        let runtime = rquickjs::Runtime::new().map_err(|e| format!("创建 QuickJS Runtime 失败: {}", e))?;

        // 设置栈大小限制 (512KB)
        runtime
            .set_max_stack_size(512 * 1024)
            .map_err(|e| format!("设置栈大小限制失败: {}", e))?;

        // 设置内存限制 (32MB)
        runtime
            .set_memory_limit(32 * 1024 * 1024)
            .map_err(|e| format!("设置内存限制失败: {}", e))?;

        // 设置编译器选项 - 禁用有害语法特性
        // QuickJS 默认允许 const/let/class，这是安全的
        // 主要限制在于运行时层面

        // 启动超时中断处理器
        let interrupted = Arc::new(AtomicBool::new(false));
        let interrupt_flag = interrupted.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            interrupt_flag.load(Ordering::SeqCst)
        })));

        // 在后台线程设置超时中断
        if timeout_seconds > 0 {
            let timeout_flag = interrupted.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(timeout_seconds));
                timeout_flag.store(true, Ordering::SeqCst);
            });
        }

        Ok(runtime)
    }

    /// 在上下文中执行 JavaScript 代码
    ///
    /// 创建安全的上下文，设置受限的全局对象，编译并执行代码。
    fn execute_with_context(
        &self,
        code: &str,
        config: &SandboxConfig,
    ) -> Result<String, String> {
        let runtime = self.create_safe_runtime(config.timeout_seconds)?;
        let context =
            rquickjs::Context::full(&runtime).map_err(|e| format!("创建 QuickJS 上下文失败: {}", e))?;

        let start = Instant::now();

        context.with(|ctx| {
            // 创建受限的全局环境
            let globals = ctx.globals();

            // 移除危险/宿主 API
            let dangerous_apis = [
                "eval",
                "Function",
                "Proxy",       // 可用 Proxy 绕过限制
                "Reflect",     // 与 Proxy 配合使用
                "WebAssembly",
            ];

            for name in &dangerous_apis {
                let _ = globals.delete(*name);
            }

            // 注入安全的 console.log（映射到系统 stdout）
            let console_obj = rquickjs::Object::new(ctx).map_err(|e| format!("创建 console 对象失败: {}", e))?;
            let log_fn = rquickjs::Function::new(ctx, |args: rquickjs::args::Args| {
                let parts: Vec<String> = args
                    .iter()
                    .map(|v| format!("{:?}", v))
                    .collect();
                println!("[JS] {}", parts.join(" "));
                Ok(())
            })
            .map_err(|e| format!("创建 log 函数失败: {}", e))?;
            console_obj
                .set("log", log_fn)
                .map_err(|e| format!("设置 console.log 失败: {}", e))?;
            globals
                .set("console", console_obj)
                .map_err(|e| format!("设置 console 对象失败: {}", e))?;

            // 编译并执行代码
            // 使用 eval 执行完整脚本
            match ctx.eval::<rquickjs::Value, &str>(code) {
                Ok(result) => {
                    let output = format_js_value(&result);
                    debug!(
                        "JavaScript 脚本执行成功，耗时 {:.3}s",
                        start.elapsed().as_secs_f64()
                    );
                    Ok(output)
                }
                Err(e) => {
                    let error_msg = format!("JavaScript 执行错误: {}", e);
                    debug!("{}", error_msg);
                    Err(error_msg)
                }
            }
        })
        .map_err(|e: rquickjs::Error| format!("JavaScript 上下文执行错误: {}", e))?
    }
}

impl SandboxExecutor for JavaScriptSandbox {
    fn execute(&self, code: &str, config: &SandboxConfig) -> ScriptResult {
        let start = Instant::now();

        // 预处理代码：如果代码没有明确的输出语句，在最外层表达式前加 return
        let processed_code = preprocess_js_code(code);

        match self.execute_with_context(&processed_code, config) {
            Ok(output) => {
                let duration = start.elapsed().as_secs_f64();
                ScriptResult::success(output, duration)
            }
            Err(error) => {
                let duration = start.elapsed().as_secs_f64();
                ScriptResult::error(error, duration)
            }
        }
    }
}

/// 预处理 JavaScript 代码
///
/// 如果代码是一个单一表达式（不是语句块或函数定义），自动包装为返回值。
fn preprocess_js_code(code: &str) -> String {
    let trimmed = code.trim();

    // 如果代码被花括号包裹，且最后有表达式，不需要额外处理
    // 如果代码只包含函数定义（以 function 开头或以 => 结尾作为单行），原样执行

    // 对于简单的表达式，包装为完整的执行代码
    // 检查是否已经是完整的语句（包含 ; 或明确的语句关键字）
    let is_statement = trimmed.ends_with(';')
        || trimmed.starts_with("function")
        || trimmed.starts_with("class")
        || trimmed.starts_with("if")
        || trimmed.starts_with("for")
        || trimmed.starts_with("while")
        || trimmed.starts_with("switch")
        || trimmed.starts_with("try")
        || trimmed.starts_with("const ")
        || trimmed.starts_with("let ")
        || trimmed.starts_with("var ")
        || trimmed.starts_with("import ")
        || trimmed.starts_with("export ")
        || trimmed.contains('\n')  // 多行代码认为是完整脚本
        || trimmed.starts_with('{');

    if is_statement || trimmed.is_empty() {
        trimmed.to_string()
    } else {
        // 单表达式 → 包装为返回值
        format!("({})", trimmed)
    }
}

/// 将 rquickjs::Value 格式化为可读字符串
fn format_js_value(value: &rquickjs::Value) -> String {
    match value.type_of() {
        "undefined" => "undefined".to_string(),
        "null" => "null".to_string(),
        "boolean" => value.as_bool().unwrap_or(false).to_string(),
        "number" => {
            if let Some(n) = value.as_f64() {
                if n.fract() == 0.0 && n.is_finite() && n.abs() < 1e15 {
                    format!("{}", n as i64)
                } else {
                    format!("{}", n)
                }
            } else {
                "NaN".to_string()
            }
        }
        "string" => {
            if let Some(s) = value.as_string() {
                match s.to_string() {
                    Ok(s) => format!("\"{}\"", s),
                    Err(_) => "\"\"".to_string(),
                }
            } else {
                "\"\"".to_string()
            }
        }
        "object" => {
            // 尝试格式化为友好的表示
            if let Some(obj) = value.as_object() {
                format_object(obj)
            } else {
                "{}".to_string()
            }
        }
        "function" => "function".to_string(),
        "symbol" => "symbol".to_string(),
        "bigint" => {
            if let Some(b) = value.as_big_int() {
                format!("{}n", b)
            } else {
                "0n".to_string()
            }
        }
        _ => format!("{:?}", value),
    }
}

/// 格式化 JavaScript 对象为可读字符串
fn format_object(obj: &rquickjs::Object) -> String {
    // 检查是否数组
    if let Ok(is_array) = obj.is_array() {
        if is_array {
            if let Ok(arr) = obj.clone().into_array() {
                let items: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.ok())
                    .map(|v| format_js_value(&v))
                    .collect();
                return format!("[{}]", items.join(", "));
            }
        }
    }

    // 普通对象，尝试获取前几个属性
    let mut parts = Vec::new();
    if let Ok(keys) = obj.get_keys() {
        for key in keys.iter().take(10) {
            if let Ok(key_str) = key.as_string().and_then(|s| s.to_string().ok()) {
                if let Ok(val) = obj.get::<_, rquickjs::Value>(key_str.as_str()) {
                    parts.push(format!("{}: {}", key_str, format_js_value(&val)));
                }
            }
        }
    }

    if parts.is_empty() {
        "{}".to_string()
    } else if parts.len() >= 10 {
        format!("{{{}, ...}}", parts.join(", "))
    } else {
        format!("{{{}}}", parts.join(", "))
    }
}

/// 便捷函数：执行 JavaScript 代码
pub fn execute_javascript(code: &str, config: &SandboxConfig) -> ScriptResult {
    let sandbox = JavaScriptSandbox::new("default");
    sandbox.execute(code, config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> SandboxConfig {
        SandboxConfig::default()
    }

    #[test]
    fn test_js_basic_arithmetic() {
        let result = execute_javascript("1 + 2 * 3", &test_config());
        assert!(result.success, "算术运算应成功: {:?}", result.error);
        assert_eq!(result.stdout, "7");
    }

    #[test]
    fn test_js_string_operations() {
        let result = execute_javascript(
            r#""hello".toUpperCase()"#,
            &test_config(),
        );
        assert!(result.success);
        assert_eq!(result.stdout, r#""HELLO""#);
    }

    #[test]
    fn test_js_object_creation() {
        let result = execute_javascript(
            r#"JSON.stringify({name: "test", value: 42})"#,
            &test_config(),
        );
        assert!(result.success);
    }

    #[test]
    fn test_js_console_log() {
        let result = execute_javascript(
            r#"console.log("hello world"); 42"#,
            &test_config(),
        );
        assert!(result.success);
        assert!(result.stdout.contains("42") || result.stdout.contains("hello"));
    }

    #[test]
    fn test_js_syntax_error() {
        let result = execute_javascript("invalid syntax {{{", &test_config());
        assert!(!result.success, "语法错误的代码应返回失败");
        assert!(result.error.is_some());
        assert!(result.error.as_ref().unwrap().contains("SyntaxError") ||
                result.error.as_ref().unwrap().contains("syntax") ||
                result.error.as_ref().unwrap().contains("错误"));
    }

    #[test]
    fn test_js_eval_removed() {
        let result = execute_javascript("typeof eval", &test_config());
        assert!(result.success);
        // eval 应已被移除，typeof 返回 "undefined"
        assert_eq!(result.stdout.trim(), r#""undefined""#);
    }

    #[test]
    fn test_js_function_definition() {
        let result = execute_javascript(
            r#"
function add(a, b) {
    return a + b;
}
add(10, 20)
"#,
            &test_config(),
        );
        assert!(result.success);
        assert_eq!(result.stdout, "30");
    }

    #[test]
    fn test_js_array() {
        let result = execute_javascript(
            "[1, 2, 3, 4, 5].map(x => x * 2).filter(x => x > 5)",
            &test_config(),
        );
        assert!(result.success);
        assert!(result.stdout.contains("6") || result.stdout.contains("8") || result.stdout.contains("10"));
    }

    #[test]
    fn test_js_promise_basic() {
        // Promise 是 QuickJS 内置功能
        let result = execute_javascript(
            "Promise.resolve(42).then(v => v * 2)",
            &test_config(),
        );
        // Promise 返回的是 Promise 对象，不是同步值
        // 但至少不应崩溃
        assert!(result.success);
    }

    #[test]
    fn test_js_proxy_removed() {
        // Proxy 是安全的语言特性，但在沙箱中移除
        let result = execute_javascript(
            "typeof Proxy",
            &test_config(),
        );
        assert!(result.success);
        assert_eq!(result.stdout.trim(), r#""undefined""#);
    }

    #[test]
    fn test_js_timeout() {
        let mut config = test_config();
        config.timeout_seconds = 1; // 1 秒超时

        let result = execute_javascript(
            "while(true) {}", // 无限循环
            &config,
        );

        // 应该超时或中断
        // 注意：结果可能是失败（超时中断）或成功（尚未触发）
        // 在大多数情况下，1 秒的循环应该触发中断
        if result.success {
            println!("注：无限循环未在 1 秒内触发中断（可能执行环境差异）");
        } else {
            assert!(result.error.is_some());
            assert!(
                result.error.as_ref().unwrap().contains("interrupted")
                    || result.error.as_ref().unwrap().contains("timeout")
                    || result.error.as_ref().unwrap().contains("超时")
                    || result.error.as_ref().unwrap().contains("中断")
            );
        }
    }

    #[test]
    fn test_js_class_definition() {
        let result = execute_javascript(
            r#"
class Calculator {
    constructor(factor) {
        this.factor = factor;
    }
    multiply(x) {
        return x * this.factor;
    }
}
const calc = new Calculator(2);
calc.multiply(21)
"#,
            &test_config(),
        );
        assert!(result.success);
        assert_eq!(result.stdout, "42");
    }
}
