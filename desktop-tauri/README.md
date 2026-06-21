//! # Small Agent — Desktop UI
//!
//! 基于 Tauri v2 的桌面客户端，内嵌 Web UI，提供原生桌面体验。
//!
//! ## 架构说明
//!
//! 桌面应用采用 后端服务 + 前端 WebView 分离架构：
//!
//! 1. **后端服务**: `small-agent serve` 提供 HTTP/WS API（本地运行）
//! 2. **WebView**: Tauri 内嵌浏览器加载 Web UI，通过 WebSocket 连接后端
//!
//! ## 开发模式
//!
//! 1. 启动后端服务：
//! ```bash
//! cd ../
//! cargo run -- serve
//! ```
//!
//! 2. 启动 Tauri 开发模式（连接 localhost:8080）：
//! ```bash
//! cd desktop-tauri
//! npm run tauri dev
//! ```
//!
//! ## 构建发布
//!
//! ```bash
//! cd desktop-tauri
//! npm run tauri build
//! ```
//!
//! ## 支持平台
//!
//! | 平台 | 安装格式 |
//! |------|---------|
//! | Windows | `.msi` / `.exe` (NSIS) |
//! | Linux   | `.deb` / `.AppImage` |
//! | macOS   | `.dmg` |
//!
//! ## 原生功能
//!
//! - 🌐 内嵌 WebView 加载 Web UI
//! - 🗂️ 原生菜单栏（文件/编辑/视图/帮助）
//! - 🗄️ 系统托盘图标（最小化到托盘）
//! - 🔔 系统通知（任务完成/消息提醒）
//! - 📋 剪贴板集成
//! - ⌨️ 全局快捷键
