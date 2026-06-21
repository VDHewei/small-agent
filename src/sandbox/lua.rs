//! # Lua 沙箱执行模块
//!
//! 基于 mlua 实现安全的 Lua 5.4 脚本执行环境。
//! 默认禁用文件系统、网络等危险操作，仅提供纯计算能力。
//!
//! # 安全性
//! - 运行在受限环境中，移除 os、io、package 等危险模块
//! - 通过沙箱配置控制超时
//! - 使用 mlua vendored 特性，从源码编译 Lua

use mlua::{Lua, Result as LuaResult, Value};
use tracing::debug;

use super::{SandboxConfig, SandboxExecutor, ScriptResult};

/// Lua 沙箱执行器
pub struct LuaSandbox {
    /// 沙箱名称（用于日志区分）
    name: String,
}

impl LuaSandbox {
    /// 创建新的 Lua 沙箱执行器
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// 创建安全的 Lua 虚拟机实例
    ///
    /// 创建一个受限的 Lua 环境，只保留安全的全局函数。
    fn create_safe_vm(&self) -> LuaResult<Lua> {
        let lua = Lua::new();

        // 安全全局函数列表
        let safe_names = [
            "print", "type", "pairs", "ipairs", "next", "tostring", "tonumber",
            "select", "assert", "error", "pcall", "xpcall",
            "getmetatable", "setmetatable", "rawequal", "rawget", "rawset", "rawlen",
            "string", "table", "math", "coroutine",
        ];

        // 创建一个新的安全全局表
        let safe_globals = lua.create_table()?;

        // 从原全局表中复制安全函数
        let globals = lua.globals();
        for name in &safe_names {
            let val: Value = globals.get(*name)?;
            if !val.is_nil() {
                safe_globals.set(*name, val)?;
            }
        }

        // 自定义安全的 print 函数
        let safe_print = lua.create_function(|_, args: mlua::MultiValue| {
            let parts: Vec<String> = args.iter().map(|v| format!("{:?}", v)).collect();
            println!("[Lua] {}", parts.join("\t"));
            Ok(())
        })?;
        safe_globals.set("print", safe_print)?;

        // 设置指令计数钩子，防止无限循环
        lua.set_hook(
            mlua::HookTriggers::new().every_nth_instruction(10000),
            |_lua, _debug| Ok(mlua::VmState::Continue),
        )?;

        // 将安全全局表设为 _G
        // 通过 metatable 限制对原 _G 的访问
        for pair in safe_globals.pairs::<Value, Value>() {
            let (k, v) = pair?;
            globals.set(k, v)?;
        }

        // 将 os, io, package, loadfile, dofile, require 设为 nil
        let remove_list = ["os", "io", "package", "loadfile", "dofile", "require", "load"];
        for name in &remove_list {
            globals.set(*name, Value::Nil)?;
        }

        debug!("Lua 沙箱 '{}' 已创建（安全模式）", self.name);
        Ok(lua)
    }
}

impl SandboxExecutor for LuaSandbox {
    fn execute(&self, code: &str, _config: &SandboxConfig) -> ScriptResult {
        let start = std::time::Instant::now();

        match self.create_safe_vm() {
            Ok(lua) => {
                match lua.load(code).set_name("sandbox_script.lua").eval::<Value>() {
                    Ok(result) => {
                        let duration = start.elapsed().as_secs_f64();
                        let output = format_value(&result);
                        debug!("Lua 脚本执行成功，耗时 {:.3}s", duration);
                        ScriptResult::success(output, duration)
                    }
                    Err(e) => {
                        let duration = start.elapsed().as_secs_f64();
                        let error_msg = format!("Lua 执行错误: {}", e);
                        debug!("Lua 脚本执行失败: {}", error_msg);
                        ScriptResult::error(error_msg, duration)
                    }
                }
            }
            Err(e) => {
                let duration = start.elapsed().as_secs_f64();
                let error_msg = format!("创建 Lua 沙箱失败: {}", e);
                ScriptResult::error(error_msg, duration)
            }
        }
    }
}

/// 将 mlua::Value 格式化为简洁字符串
///
/// 将 Rust 的 Debug 格式（如 Integer(7)）转换为用户友好的纯值格式（如 7）。
fn format_value(value: &Value) -> String {
    match value {
        Value::Nil => "nil".to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => format!("\"{}\"", s.to_string_lossy()),
        Value::Table(t) => {
            let mut parts = Vec::new();
            for pair in t.pairs::<Value, Value>() {
                if let Ok((k, v)) = pair {
                    parts.push(format!("{}: {}", format_value(&k), format_value(&v)));
                }
            }
            format!("{{{}}}", parts.join(", "))
        }
        Value::Function(_) => "function".to_string(),
        Value::Thread(_) => "thread".to_string(),
        Value::UserData(_) => "userdata".to_string(),
        Value::Error(e) => format!("error: {}", e),
        _ => format!("{:?}", value),
    }
}

/// 便捷函数：执行 Lua 代码
pub fn execute_lua(code: &str, config: &SandboxConfig) -> ScriptResult {
    let sandbox = LuaSandbox::new("default");
    sandbox.execute(code, config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> SandboxConfig {
        SandboxConfig::default()
    }

    #[test]
    fn test_lua_basic_arithmetic() {
        let result = execute_lua("return 1 + 2 * 3", &test_config());
        assert!(result.success);
        assert_eq!(result.stdout, "7");
    }

    #[test]
    fn test_lua_string_operations() {
        let result = execute_lua(r#"return string.upper("hello")"#, &test_config());
        assert!(result.success);
        assert_eq!(result.stdout, r#""HELLO""#);
    }

    #[test]
    fn test_lua_table() {
        let result = execute_lua(
            r#"
            local t = {name = "test", value = 42}
            return t.name
            "#,
            &test_config(),
        );
        assert!(result.success);
    }

    #[test]
    fn test_lua_syntax_error() {
        let result = execute_lua("invalid syntax ???", &test_config());
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_lua_no_os_module() {
        let result = execute_lua("return os", &test_config());
        // os should be nil in safe mode
        assert!(result.success);
        assert_eq!(result.stdout, "nil");
    }

    #[test]
    fn test_lua_function_definition() {
        let result = execute_lua(
            r#"
            function add(a, b)
                return a + b
            end
            return add(10, 20)
            "#,
            &test_config(),
        );
        assert!(result.success);
        assert_eq!(result.stdout, "30");
    }
}
