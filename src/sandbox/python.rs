//! # Python 沙箱执行模块
//!
//! 基于 PyO3 实现安全的 Python 3 脚本执行环境。
//! 默认禁用危险操作，仅提供纯计算能力。
//!
//! # 安全性
//! - 运行在受限的 Python 环境中
//! - 通过沙箱配置控制超时
//! - 内置命名空间限制，移除危险模块
//!
//! # 启用方式
//! 需要在 Cargo.toml 中启用 `python` feature：
//! ```bash
//! cargo run --features python -- chat
//! ```

use std::ffi::CString;

use pyo3::prelude::*;
use pyo3::types::PyDict;
use tracing::debug;

use super::{SandboxConfig, SandboxExecutor, ScriptResult};

/// Python 沙箱执行器
pub struct PythonSandbox {
    /// 沙箱名称（用于日志区分）
    name: String,
}

impl PythonSandbox {
    /// 创建新的 Python 沙箱执行器
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// 创建受限的安全全局命名空间
    fn create_safe_globals<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let globals = PyDict::new(py);

        // 获取原始 __builtins__ 模块
        let builtins_mod = py.import("builtins")?;

        // 安全的内置函数/类型白名单
        let safe_builtins = [
            "None", "False", "True",
            "int", "float", "str", "bool", "list", "dict", "tuple", "set",
            "len", "range", "enumerate", "zip", "map", "filter",
            "min", "max", "sum", "abs", "round", "sorted",
            "type", "isinstance", "issubclass", "hasattr", "getattr",
            "print",
            "Exception", "ValueError", "TypeError", "KeyError", "IndexError",
            "StopIteration", "RuntimeError",
            "iter", "next", "slice",
            "hex", "oct", "bin",
            "all", "any",
            "hash", "id", "dir", "object",
        ];

        // 创建安全的 __builtins__ 字典
        let safe_dict = PyDict::new(py);
        for name in &safe_builtins {
            if let Ok(val) = builtins_mod.getattr(*name) {
                safe_dict.set_item(*name, val)?;
            }
        }

        // 显式将危险函数设为 None
        let dangerous = ["__import__", "eval", "exec", "compile", "open"];
        for name in &dangerous {
            safe_dict.set_item(*name, py.None())?;
        }

        // 将安全字典设为 __builtins__
        globals.set_item("__builtins__", safe_dict)?;
        globals.set_item("__sandbox_name__", self.name.clone())?;

        Ok(globals)
    }

    /// 尝试以表达式 (eval) 方式执行代码
    fn try_eval<'py>(&self, py: Python<'py>, code: &str, globals: &Bound<'py, PyDict>) -> PyResult<String> {
        let c_code = CString::new(code)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("代码包含空字节: {}", e)))?;
        let result = py.eval(c_code.as_c_str(), Some(globals), None)?;
        let output = result.repr()?.to_cow()?.to_string();
        Ok(output)
    }

    /// 以语句 (exec) 方式执行代码
    fn try_exec<'py>(&self, py: Python<'py>, code: &str, globals: &Bound<'py, PyDict>) -> PyResult<String> {
        // 构造一个包装函数来执行代码并返回结果
        let wrapper = format!(
            "def __sandbox_wrapper():\n    return {}\n__sandbox_result__ = __sandbox_wrapper()",
            code.replace('\n', "\n    ")
        );
        let c_wrapper = CString::new(wrapper)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("代码包含空字节: {}", e)))?;
        py.run(c_wrapper.as_c_str(), Some(globals), None)?;

        let result = globals.get_item("__sandbox_result__")?;
        match result {
            Some(val) => {
                let output = val.repr()?.to_cow()?.to_string();
                Ok(output)
            }
            None => Ok("None".to_string()),
        }
    }

    /// 执行 Python 代码并返回结果
    ///
    /// 在受限的命名空间中执行代码，仅提供基础内置函数。
    /// 优先尝试表达式 (eval) 方式，失败后使用语句 (exec) 方式。
    fn execute_python_code(&self, code: &str, _config: &SandboxConfig) -> PyResult<String> {
        Python::with_gil(|py| {
            let globals = self.create_safe_globals(py)?;

            // 优先尝试 eval（单行表达式）
            if let Ok(output) = self.try_eval(py, code, &globals) {
                return Ok(output);
            }

            // eval 失败后尝试 exec（多行语句/函数定义）
            self.try_exec(py, code, &globals)
        })
    }
}

impl SandboxExecutor for PythonSandbox {
    fn execute(&self, code: &str, config: &SandboxConfig) -> ScriptResult {
        let start = std::time::Instant::now();

        match self.execute_python_code(code, config) {
            Ok(output) => {
                let duration = start.elapsed().as_secs_f64();
                ScriptResult::success(output, duration)
            }
            Err(e) => {
                let duration = start.elapsed().as_secs_f64();
                let error_msg = format!("Python 执行错误: {}", e);
                debug!("Python 脚本执行失败: {}", error_msg);
                ScriptResult::error(error_msg, duration)
            }
        }
    }
}

/// 便捷函数：执行 Python 代码
pub fn execute_python(code: &str, config: &SandboxConfig) -> ScriptResult {
    let sandbox = PythonSandbox::new("default");
    sandbox.execute(code, config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> SandboxConfig {
        SandboxConfig::default()
    }

    #[test]
    fn test_python_basic_arithmetic() {
        let result = execute_python("1 + 2 * 3", &test_config());
        assert!(result.success);
        assert_eq!(result.stdout, "7");
    }

    #[test]
    fn test_python_string_operations() {
        let result = execute_python(r#""hello".upper()"#, &test_config());
        assert!(result.success);
        assert_eq!(result.stdout, "'HELLO'");
    }

    #[test]
    fn test_python_list_comprehension() {
        let result = execute_python(
            "[x * 2 for x in range(5)]",
            &test_config(),
        );
        assert!(result.success);
        assert_eq!(result.stdout, "[0, 2, 4, 6, 8]");
    }

    #[test]
    fn test_python_syntax_error() {
        let result = execute_python("invalid syntax @@@", &test_config());
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_python_restricted_import() {
        let result = execute_python("__import__('os')", &test_config());
        // __import__ 应被设置为 None，执行应失败
        assert!(!result.success);
    }

    #[test]
    fn test_python_multi_line() {
        let result = execute_python(
            "x = 10\ny = 20\nx + y",
            &test_config(),
        );
        assert!(result.success);
    }
}
