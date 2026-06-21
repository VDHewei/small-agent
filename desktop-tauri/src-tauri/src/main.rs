//! Small Agent — Desktop UI 入口
//!
//! 基于 Tauri v2 框架，提供原生桌面体验：
//! - 内嵌 WebView 加载 Web UI
//! - 系统托盘图标（带右键菜单）
//! - 原生通知
//! - 全局菜单栏事件响应
//! - IPC 桥接命令

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    tray::TrayIconBuilder,
    Emitter, Manager,
};

// ════════════════════════════════════════════════════════════════
// IPC 命令
// ════════════════════════════════════════════════════════════════

/// 打开外部链接（默认浏览器）
#[tauri::command]
async fn open_external_link(url: String) -> Result<(), String> {
    // 使用 spawn_blocking 避免阻塞异步运行时
    tokio::task::spawn_blocking(move || {
        open::that(&url).map_err(|e| format!("无法打开链接: {}", e))
    })
    .await
    .map_err(|e| format!("任务失败: {}", e))?
}

/// 获取应用版本号
#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

// ════════════════════════════════════════════════════════════════
// 菜单事件处理
// ════════════════════════════════════════════════════════════════

/// 处理菜单项点击事件
fn handle_menu_event(app: &tauri::AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id();
    let id_str = id.as_ref();

    match id_str {
        // ---- 文件菜单 ----
        "new_chat" => {
            // 通过 WebView 的 eval 触发前端路由
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval("window.location.hash = '#/'");
            }
        }
        "open_skills" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval("window.location.hash = '#/skills'");
            }
        }
        "settings" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval("window.location.hash = '#/settings'");
            }
        }

        // ---- 视图菜单 ----
        "reload" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval("location.reload()");
            }
        }
        "toggle_sidebar" => {
            let _ = app.emit("toggle-sidebar", ());
        }
        "toggle_dark_mode" => {
            let _ = app.emit("toggle-dark-mode", ());
        }
        "toggle_fullscreen" => {
            if let Some(window) = app.get_webview_window("main") {
                let is_fs = window.is_fullscreen().unwrap_or(false);
                let _ = window.set_fullscreen(!is_fs);
            }
        }

        // ---- 帮助菜单 ----
        "about" => {
            let version = env!("CARGO_PKG_VERSION");
            let content = format!(
                "Small Agent v{}\n\n智能系统集成 AI Agent\n基于 Rust + Tauri v2 构建\n\n© 2025 Small Agent Contributors",
                version
            );
            let _ = app.emit("show-dialog", serde_json::json!({
                "title": "关于 Small Agent",
                "content": content,
                "kind": "info"
            }));
        }
        "docs" => {
            let _ = open::that("https://github.com/small-agent/docs");
        }
        "report_issue" => {
            let _ = open::that("https://github.com/small-agent/small-agent/issues");
        }

        // ---- 托盘菜单 ----
        "show_window" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        "hide_window" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        "quit" => {
            app.exit(0);
        }

        _ => {
            tracing::debug!("未处理的菜单事件: {}", id_str);
        }
    }
}

// ════════════════════════════════════════════════════════════════
// 托盘图标事件处理
// ════════════════════════════════════════════════════════════════

/// 处理托盘图标事件（左键单击 = 显示/隐藏窗口）
fn handle_tray_event(_tray: &tauri::tray::TrayIcon, _event: tauri::tray::TrayIconEvent) {
    if let Some(window) = _tray.app_handle().get_webview_window("main") {
        let is_visible = window.is_visible().unwrap_or(false);
        if is_visible {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

// ════════════════════════════════════════════════════════════════
// 单元测试
// ════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试 get_app_version 返回非空版本号
    #[test]
    fn test_get_app_version_non_empty() {
        let version = get_app_version();
        assert!(!version.is_empty(), "版本号不应为空");
        assert!(
            version.starts_with("0.") || version.chars().next().unwrap_or('0').is_ascii_digit(),
            "版本号应以数字开头: {}",
            version
        );
    }

    /// 测试 get_app_version 格式符合语义化版本
    #[test]
    fn test_version_format() {
        let version = get_app_version();
        let parts: Vec<&str> = version.split('.').collect();
        assert!(
            parts.len() >= 2,
            "版本号应至少包含 [major].[minor]: {}",
            version
        );
        for part in &parts {
            let numeric_part = part.split('-').next().unwrap_or(part);
            assert!(
                numeric_part.chars().all(|c| c.is_ascii_digit()),
                "版本号段应全为数字: {}",
                part
            );
        }
    }

    /// 测试 open_external_link 返回类型正确且不 panic
    ///
    /// 注意: 此测试依赖操作系统默认浏览器配置，
    /// 可能在 CI/无桌面环境下行为不一致。
    #[tokio::test]
    #[ignore = "依赖操作系统浏览器，适合手动测试"]
    async fn test_open_external_link_works() {
        let result = open_external_link("https://example.com".to_string()).await;
        // 在有浏览器的系统上应返回 Ok
        // 在无桌面环境下可能返回 Err，我们不强制断言
        if let Err(ref e) = result {
            assert!(
                e.contains("无法打开链接"),
                "错误应包含中文提示: {}",
                e
            );
        }
    }

    /// 测试所有已注册菜单 ID 无重复且格式正确
    #[test]
    fn test_menu_event_ids_are_valid() {
        let registered_ids = [
            "new_chat",
            "open_skills",
            "settings",
            "reload",
            "toggle_sidebar",
            "toggle_dark_mode",
            "toggle_fullscreen",
            "about",
            "docs",
            "report_issue",
            "show_window",
            "hide_window",
            "quit",
        ];

        let mut seen = std::collections::HashSet::new();
        for id in &registered_ids {
            assert!(!id.is_empty(), "菜单 ID 不应为空");
            assert!(
                seen.insert(id),
                "菜单 ID '{}' 存在重复定义",
                id
            );
        }
        assert_eq!(
            seen.len(),
            registered_ids.len(),
            "菜单 ID 数量不匹配"
        );
    }

    /// 测试 env!("CARGO_PKG_VERSION") 编译时宏的正确性
    #[test]
    fn test_cargo_pkg_version_available() {
        let version = env!("CARGO_PKG_VERSION");
        assert!(!version.is_empty());
        assert!(version.contains('.'), "版本号应包含点分隔符");
    }

    /// 测试 tray-icon feature 正确启用（验证 TrayIconId 可用）
    #[test]
    fn test_tray_feature_enabled() {
        let _id = tauri::tray::TrayIconId::new("test-tray");
    }
}

// ════════════════════════════════════════════════════════════════
// 应用主入口
// ════════════════════════════════════════════════════════════════

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    tauri::Builder::default()
        // 注册 IPC 命令
        .invoke_handler(tauri::generate_handler![
            open_external_link,
            get_app_version,
        ])
        // 安装插件
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        // 应用初始化
        .setup(|app| {
            // ---- 构建系统菜单 ----
            let file_menu = SubmenuBuilder::new(app, "文件")
                .item(&MenuItemBuilder::with_id("new_chat", "新建会话")
                    .accelerator("CmdOrCtrl+N").build(app)?)
                .item(&MenuItemBuilder::with_id("open_skills", "技能管理")
                    .accelerator("CmdOrCtrl+K").build(app)?)
                .separator()
                .item(&MenuItemBuilder::with_id("settings", "设置")
                    .accelerator("CmdOrCtrl+,").build(app)?)
                .separator()
                .quit()
                .build()?;

            let edit_menu = SubmenuBuilder::new(app, "编辑")
                .undo()
                .redo()
                .separator()
                .cut()
                .copy()
                .paste()
                .select_all()
                .build()?;

            let view_menu = SubmenuBuilder::new(app, "视图")
                .item(&MenuItemBuilder::with_id("reload", "重新加载")
                    .accelerator("CmdOrCtrl+R").build(app)?)
                .item(&MenuItemBuilder::with_id("toggle_sidebar", "切换侧边栏")
                    .accelerator("CmdOrCtrl+B").build(app)?)
                .separator()
                .item(&MenuItemBuilder::with_id("toggle_dark_mode", "切换亮/暗主题")
                    .accelerator("CmdOrCtrl+Shift+T").build(app)?)
                .separator()
                .item(&MenuItemBuilder::with_id("toggle_fullscreen", "全屏")
                    .accelerator("F11").build(app)?)
                .build()?;

            let help_menu = SubmenuBuilder::new(app, "帮助")
                .item(&MenuItemBuilder::with_id("about", "关于 Small Agent").build(app)?)
                .item(&MenuItemBuilder::with_id("docs", "文档").build(app)?)
                .item(&MenuItemBuilder::with_id("report_issue", "报告问题").build(app)?)
                .build()?;

            let menu = MenuBuilder::new(app)
                .item(&file_menu)
                .item(&edit_menu)
                .item(&view_menu)
                .item(&help_menu)
                .build()?;

            app.set_menu(menu)?;

            // ---- 注册全局菜单事件监听 ----
            app.on_menu_event(handle_menu_event);

            // ---- 构建系统托盘 ----
            let tray_menu = MenuBuilder::new(app)
                .item(&MenuItemBuilder::with_id("show_window", "显示窗口")
                    .accelerator("CmdOrCtrl+Shift+S").build(app)?)
                .item(&MenuItemBuilder::with_id("hide_window", "隐藏窗口")
                    .accelerator("CmdOrCtrl+Shift+H").build(app)?)
                .separator()
                .item(&MenuItemBuilder::with_id("quit", "退出")
                    .accelerator("CmdOrCtrl+Q").build(app)?)
                .build()?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Small Agent — 智能系统集成 AI Agent")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(handle_menu_event)
                .on_tray_icon_event(handle_tray_event)
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 Small Agent 桌面应用失败");
}
