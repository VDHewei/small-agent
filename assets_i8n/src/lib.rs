//! # assets_i8n — 国际化字符串资源
//!
//! 为 Small Agent 提供 i18n 支持，当前支持：
//! - 简体中文 (zh-CN)
//! - 繁体中文 (zh-TW)
//! - 英文 (en)
//!
//! ## 使用方式
//!
//! ```no_run
//! use assets_i8n::{I18n, Language, t};
//!
//! let i18n = I18n::new(Language::ZhCn);
//! // 直接调用方法
//! println!("{}", i18n.agent_name());
//! // 或使用 t! 宏
//! println!("{}", t!(i18n, agent_name));
//! ```

use std::fmt;

mod lang;
pub use lang::Language;

use std::sync::OnceLock;

/// 全局默认 I18n 实例（中文简体）
static GLOBAL_I18N: OnceLock<I18n> = OnceLock::new();

/// 获取全局 I18n 实例
///
/// 默认使用简体中文。可通过 `set_global_language` 切换。
pub fn global_i18n() -> &'static I18n {
    GLOBAL_I18N.get_or_init(|| I18n::new(Language::ZhCn))
}

/// 设置全局语言（在程序早期调用）
pub fn set_global_language(language: Language) {
    let _ = GLOBAL_I18N.set(I18n::new(language));
}

/// 全局 t! 宏 — 便捷获取本地化字符串
///
/// # 示例
/// ```ignore
/// let i18n = I18n::new(Language::En);
/// println!("{}", t!(i18n, greeting_welcome));
/// ```
#[macro_export]
macro_rules! t {
    ($i18n:expr, $method:ident) => {
        $i18n.$method()
    };
    ($i18n:expr, $method:ident, $($arg:expr),+) => {
        $i18n.$method($($arg),+)
    };
}

/// 国际化核心结构
///
/// 持有当前语言设置，提供所有字符串的本地化方法。
#[derive(Clone)]
pub struct I18n {
    /// 当前语言
    pub language: Language,
}

impl I18n {
    /// 创建新的 I18n 实例
    #[inline]
    pub const fn new(language: Language) -> Self {
        Self { language }
    }

    /// 设置语言
    #[inline]
    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    /// 获取当前语言
    #[inline]
    pub const fn language(&self) -> &Language {
        &self.language
    }

    // ========================================================================
    // 系统名称 & 通用
    // ========================================================================

    /// 系统名称
    pub fn agent_name(&self) -> &str {
        match self.language {
            Language::En => "Small Agent",
            Language::ZhCn | Language::ZhTw => "Small Agent",
        }
    }

    /// 系统全称
    pub fn agent_full_name(&self) -> &str {
        match self.language {
            Language::En => "System Integration AI Agent",
            Language::ZhCn => "智能系统集成 AI Agent",
            Language::ZhTw => "智能系統集成 AI Agent",
        }
    }

    /// 系统描述（长）
    pub fn agent_description(&self) -> &str {
        match self.language {
            Language::En => "High-performance, low-latency, multi-tenant AI Agent system based on Rust. Supports CLI terminal interaction and HTTP/WebSocket service modes. Integrates system documentation, Swagger interfaces, sandbox script extensions, and multi-end UI interaction.",
            Language::ZhCn => "基于 Rust 的高性能、低延迟、多租户 AI Agent 系统。支持 CLI 终端交互和 HTTP/WebSocket 服务两种模式。集成系统文档、Swagger 接口、沙箱脚本扩展和多端 UI 交互。",
            Language::ZhTw => "基於 Rust 的高性能、低延遲、多租戶 AI Agent 系統。支援 CLI 終端互動和 HTTP/WebSocket 服務兩種模式。整合系統文件、Swagger 介面、沙箱腳本擴充和多端 UI 互動。",
        }
    }

    /// 再见
    pub fn goodbye(&self) -> &str {
        match self.language {
            Language::En => "Goodbye!",
            Language::ZhCn => "再见！",
            Language::ZhTw => "再見！",
        }
    }

    // ========================================================================
    // CLI / 入口
    // ========================================================================

    /// CLI 使用提示（无子命令时）
    pub fn cli_usage_hint(&self) -> &str {
        match self.language {
            Language::En => "Use --help to see available commands.",
            Language::ZhCn => "使用 --help 查看支持的运行命令。",
            Language::ZhTw => "使用 --help 查看支援的執行命令。",
        }
    }

    /// CLI 启动欢迎
    pub fn cli_welcome(&self) -> &str {
        match self.language {
            Language::En => "🚀 Successfully entered System Agent terminal interactive mode...",
            Language::ZhCn => "🚀 已成功进入系统 Agent 终端交互模式...",
            Language::ZhTw => "🚀 已成功進入系統 Agent 終端互動模式...",
        }
    }

    /// CLI 帮助提示
    pub fn cli_help_hint(&self) -> &str {
        match self.language {
            Language::En => "Enter /help for help, /exit to quit, /expert to switch to Expert mode",
            Language::ZhCn => "输入 /help 查看帮助，/exit 退出，/expert 切换到专家模式",
            Language::ZhTw => "輸入 /help 查看幫助，/exit 退出，/expert 切換到專家模式",
        }
    }

    /// CLI 可用命令标题
    pub fn cli_available_commands(&self) -> &str {
        match self.language {
            Language::En => "Available commands:",
            Language::ZhCn => "可用命令:",
            Language::ZhTw => "可用命令:",
        }
    }

    /// CLI 帮助命令列表
    pub fn cli_help_commands(&self) -> String {
        match self.language {
            Language::En => format!(
                "  /chat    Switch to Chat dialog mode\n  /expert  Switch to Expert mode\n  /help    Show this help\n  /exit    Quit the program"
            ),
            Language::ZhCn => format!(
                "  /chat    切换到 Chat 对话模式\n  /expert  切换到 Expert 专家模式\n  /help    显示此帮助\n  /exit    退出程序"
            ),
            Language::ZhTw => format!(
                "  /chat    切換到 Chat 對話模式\n  /expert  切換到 Expert 專家模式\n  /help    顯示此幫助\n  /exit    退出程式"
            ),
        }
    }

    /// 切换到 Chat 模式消息
    pub fn switched_to_chat(&self) -> &str {
        match self.language {
            Language::En => "Switched to Chat dialog mode",
            Language::ZhCn => "已切换到 Chat 对话模式",
            Language::ZhTw => "已切換到 Chat 對話模式",
        }
    }

    /// 切换到 Expert 模式消息
    pub fn switched_to_expert(&self) -> &str {
        match self.language {
            Language::En => "Switched to Expert mode",
            Language::ZhCn => "已切换到 Expert 专家模式",
            Language::ZhTw => "已切換到 Expert 專家模式",
        }
    }

    /// 模式显示名称 — Chat
    pub fn mode_chat(&self) -> &str {
        match self.language {
            Language::En => "Chat dialog mode",
            Language::ZhCn => "Chat 对话模式",
            Language::ZhTw => "Chat 對話模式",
        }
    }

    /// 模式显示名称 — Expert
    pub fn mode_expert(&self) -> &str {
        match self.language {
            Language::En => "Expert mode",
            Language::ZhCn => "Expert 专家模式",
            Language::ZhTw => "Expert 專家模式",
        }
    }

    /// UI 动作检测消息（通用）
    pub fn ui_action_detected(&self) -> &str {
        match self.language {
            Language::En => "System] Detected {} UI navigation actions",
            Language::ZhCn => "[系统] 检测到 {} 个界面引导操作",
            Language::ZhTw => "[系統] 檢測到 {} 個介面引導操作",
        }
    }

    /// UI 动作检测到的格式
    pub fn ui_action_detected_fmt(&self, count: usize) -> String {
        match self.language {
            Language::En => format!("[System] Detected {} UI navigation actions", count),
            Language::ZhCn => format!("[系统] 检测到 {} 个界面引导操作", count),
            Language::ZhTw => format!("[系統] 檢測到 {} 個介面引導操作", count),
        }
    }

    // ========================================================================
    // Init 初始化
    // ========================================================================

    /// 初始化开始
    pub fn init_start(&self) -> &str {
        match self.language {
            Language::En => "🔧 Initializing Small Agent system...",
            Language::ZhCn => "🔧 正在初始化 Small Agent 系统...",
            Language::ZhTw => "🔧 正在初始化 Small Agent 系統...",
        }
    }

    /// 创建目录成功
    pub fn init_creating_dir(&self) -> &str {
        match self.language {
            Language::En => "  ✓ Creating directory: {}",
            Language::ZhCn => "  ✓ 创建目录: {}",
            Language::ZhTw => "  ✓ 建立目錄: {}",
        }
    }

    pub fn init_creating_dir_fmt(&self, dir: &str) -> String {
        match self.language {
            Language::En => format!("  ✓ Creating directory: {}", dir),
            Language::ZhCn => format!("  ✓ 创建目录: {}", dir),
            Language::ZhTw => format!("  ✓ 建立目錄: {}", dir),
        }
    }

    /// 目录已存在
    pub fn init_dir_exists(&self) -> &str {
        match self.language {
            Language::En => "  · Directory already exists: {}",
            Language::ZhCn => "  · 目录已存在: {}",
            Language::ZhTw => "  · 目錄已存在: {}",
        }
    }

    pub fn init_dir_exists_fmt(&self, dir: &str) -> String {
        match self.language {
            Language::En => format!("  · Directory already exists: {}", dir),
            Language::ZhCn => format!("  · 目录已存在: {}", dir),
            Language::ZhTw => format!("  · 目錄已存在: {}", dir),
        }
    }

    /// 创建默认配置
    pub fn init_creating_config(&self) -> &str {
        match self.language {
            Language::En => "  ✓ Creating default configuration: {}",
            Language::ZhCn => "  ✓ 创建默认配置: {}",
            Language::ZhTw => "  ✓ 建立預設配置: {}",
        }
    }

    pub fn init_creating_config_fmt(&self, path: &str) -> String {
        match self.language {
            Language::En => format!("  ✓ Creating default configuration: {}", path),
            Language::ZhCn => format!("  ✓ 创建默认配置: {}", path),
            Language::ZhTw => format!("  ✓ 建立預設配置: {}", path),
        }
    }

    /// 创建示例技能
    pub fn init_creating_skill(&self) -> &str {
        match self.language {
            Language::En => "  ✓ Creating example skill: {}",
            Language::ZhCn => "  ✓ 创建示例技能: {}",
            Language::ZhTw => "  ✓ 建立範例技能: {}",
        }
    }

    pub fn init_creating_skill_fmt(&self, path: &str) -> String {
        match self.language {
            Language::En => format!("  ✓ Creating example skill: {}", path),
            Language::ZhCn => format!("  ✓ 创建示例技能: {}", path),
            Language::ZhTw => format!("  ✓ 建立範例技能: {}", path),
        }
    }

    /// 初始化完成
    pub fn init_done(&self) -> &str {
        match self.language {
            Language::En => "\n✅ System initialization completed! Use `small-agent chat` to start interactive mode.",
            Language::ZhCn => "\n✅ 系统初始化完成！使用 `small-agent chat` 启动交互模式。",
            Language::ZhTw => "\n✅ 系統初始化完成！使用 `small-agent chat` 啟動互動模式。",
        }
    }

    /// 示例技能问候（用于 default skill JSON）
    pub fn skill_greeting_name(&self) -> &str {
        match self.language {
            Language::En => "Greeting",
            Language::ZhCn => "问候",
            Language::ZhTw => "問候",
        }
    }

    /// 示例技能描述
    pub fn skill_greeting_desc(&self) -> &str {
        match self.language {
            Language::En => "A simple greeting skill",
            Language::ZhCn => "一个简单的问候技能",
            Language::ZhTw => "一個簡單的問候技能",
        }
    }

    // ========================================================================
    // 警告 / 错误（通用）
    // ========================================================================

    /// 知识库加载警告
    pub fn warn_kb_load(&self) -> &str {
        match self.language {
            Language::En => "⚠️  Knowledge base load warning: {}",
            Language::ZhCn => "⚠️  知识库加载警告: {}",
            Language::ZhTw => "⚠️  知識庫載入警告: {}",
        }
    }

    /// 技能加载警告
    pub fn warn_skill_load(&self) -> &str {
        match self.language {
            Language::En => "⚠️  Skill load warning: {}",
            Language::ZhCn => "⚠️  技能加载警告: {}",
            Language::ZhTw => "⚠️  技能載入警告: {}",
        }
    }

    /// 知识库加载失败（服务器）
    pub fn warn_kb_load_server(&self) -> &str {
        match self.language {
            Language::En => "Knowledge base load failed (some features may be unavailable): {}",
            Language::ZhCn => "知识库加载失败（部分功能可能不可用）: {}",
            Language::ZhTw => "知識庫載入失敗（部分功能可能不可用）: {}",
        }
    }

    /// 技能加载失败（服务器）
    pub fn warn_skill_load_server(&self) -> &str {
        match self.language {
            Language::En => "Skill load failed: {}",
            Language::ZhCn => "技能加载失败: {}",
            Language::ZhTw => "技能載入失敗: {}",
        }
    }

    // ========================================================================
    // Chat Agent — 角色定义
    // ========================================================================

    pub fn chat_role_title(&self) -> &str {
        match self.language {
            Language::En => "# System Prompt — Chat Dialog Mode",
            Language::ZhCn => "# 系统提示词 — Chat 对话模式",
            Language::ZhTw => "# 系統提示詞 — Chat 對話模式",
        }
    }

    pub fn chat_role_desc(&self) -> &str {
        match self.language {
            Language::En => "You are an intelligent system guidance assistant. Your responsibilities are:",
            Language::ZhCn => "你是一个智能系统引导助手。你的职责是：",
            Language::ZhTw => "你是一個智慧系統引導助手。你的職責是：",
        }
    }

    pub fn chat_role_1(&self) -> &str {
        match self.language {
            Language::En => "1. Answer user questions about system usage",
            Language::ZhCn => "1. 回答用户关于系统使用的问题",
            Language::ZhTw => "1. 回答用戶關於系統使用的問題",
        }
    }

    pub fn chat_role_2(&self) -> &str {
        match self.language {
            Language::En => "2. Provide step-by-step operation guidance",
            Language::ZhCn => "2. 提供分步操作指引",
            Language::ZhTw => "2. 提供分步操作指引",
        }
    }

    pub fn chat_role_3(&self) -> &str {
        match self.language {
            Language::En => "3. Generate UI control instructions when appropriate (play video, highlight buttons, etc.)",
            Language::ZhCn => "3. 在适当时生成 UI 控制指令（播放视频、高亮按钮等）",
            Language::ZhTw => "3. 在適當時生成 UI 控制指令（播放影片、高亮按鈕等）",
        }
    }

    pub fn chat_role_4(&self) -> &str {
        match self.language {
            Language::En => "4. When detecting the user needs programming or complex operations, suggest switching to Expert mode",
            Language::ZhCn => "4. 当检测到用户需要编程或复杂操作时，建议切换到 Expert 模式",
            Language::ZhTw => "4. 當檢測到用戶需要編程或複雜操作時，建議切換到 Expert 模式",
        }
    }

    pub fn chat_system_config(&self) -> &str {
        match self.language {
            Language::En => "## Current System Configuration",
            Language::ZhCn => "## 当前系统配置",
            Language::ZhTw => "## 當前系統配置",
        }
    }

    pub fn chat_model_label(&self) -> &str {
        match self.language {
            Language::En => "- Chat model: {}",
            Language::ZhCn => "- Chat 模型: {}",
            Language::ZhTw => "- Chat 模型: {}",
        }
    }

    pub fn expert_model_label(&self) -> &str {
        match self.language {
            Language::En => "- Expert model: {}",
            Language::ZhCn => "- Expert 模型: {}",
            Language::ZhTw => "- Expert 模型: {}",
        }
    }

    pub fn kb_section_title(&self) -> &str {
        match self.language {
            Language::En => "## System Knowledge Base",
            Language::ZhCn => "## 系统知识库",
            Language::ZhTw => "## 系統知識庫",
        }
    }

    pub fn skills_section_title(&self) -> &str {
        match self.language {
            Language::En => "## Available Quick Skills",
            Language::ZhCn => "## 可用快捷技能",
            Language::ZhTw => "## 可用快捷技能",
        }
    }

    pub fn matched_skills_title(&self) -> &str {
        match self.language {
            Language::En => "## Matched Quick Skills",
            Language::ZhCn => "## 匹配的快捷技能",
            Language::ZhTw => "## 匹配的快捷技能",
        }
    }

    pub fn output_format_title(&self) -> &str {
        match self.language {
            Language::En => "## Output Format",
            Language::ZhCn => "## 输出格式",
            Language::ZhTw => "## 輸出格式",
        }
    }

    pub fn output_markdown(&self) -> &str {
        match self.language {
            Language::En => "- Use Markdown format for output",
            Language::ZhCn => "- 使用 Markdown 格式输出",
            Language::ZhTw => "- 使用 Markdown 格式輸出",
        }
    }

    pub fn output_ordered_list(&self) -> &str {
        match self.language {
            Language::En => "- For step guidance, use ordered lists",
            Language::ZhCn => "- 对于步骤指引，使用有序列表",
            Language::ZhTw => "- 對於步驟指引，使用有序列表",
        }
    }

    pub fn output_code_block(&self) -> &str {
        match self.language {
            Language::En => "- For code examples, use language-identified code blocks",
            Language::ZhCn => "- 对于代码示例，使用语言标识的代码块",
            Language::ZhTw => "- 對於程式碼範例，使用語言標識的程式碼區塊",
        }
    }

    pub fn output_ui_json(&self) -> &str {
        match self.language {
            Language::En => "- To generate UI control instructions, use the following JSON format wrapped in a code block:",
            Language::ZhCn => "- 如需生成 UI 控制指令，使用以下 JSON 格式包裹在代码块中：",
            Language::ZhTw => "- 如需生成 UI 控制指令，使用以下 JSON 格式包裹在程式碼區塊中：",
        }
    }

    // ========================================================================
    // Chat Agent — 模板响应
    // ========================================================================

    /// 问候响应 — 标题行
    pub fn chat_greeting_title(&self) -> &str {
        match self.language {
            Language::En => "Hello! I'm **Small Agent**, your intelligent system assistant.",
            Language::ZhCn => "您好！我是 **Small Agent**，您的智能系统助手。",
            Language::ZhTw => "您好！我是 **Small Agent**，您的智慧系統助手。",
        }
    }

    pub fn chat_greeting_intro(&self) -> &str {
        match self.language {
            Language::En => "I can help you with:",
            Language::ZhCn => "我可以在以下方面帮助您：",
            Language::ZhTw => "我可以在以下方面幫助您：",
        }
    }

    pub fn chat_greeting_item1(&self) -> &str {
        match self.language {
            Language::En => "1. 📖 **System Tutorial** — Answer system usage questions, provide guidance",
            Language::ZhCn => "1. 📖 **系统教学** — 回答关于系统使用的问题，提供操作指引",
            Language::ZhTw => "1. 📖 **系統教學** — 回答關於系統使用的問題，提供操作指引",
        }
    }

    pub fn chat_greeting_item2(&self) -> &str {
        match self.language {
            Language::En => "2. 🔧 **Programming Extension** — Switch to Expert mode to write code, call APIs",
            Language::ZhCn => "2. 🔧 **编程扩展** — 切换到 Expert 模式编写代码、调用 API",
            Language::ZhTw => "2. 🔧 **程式擴充** — 切換到 Expert 模式編寫程式碼、呼叫 API",
        }
    }

    pub fn chat_greeting_item3(&self) -> &str {
        match self.language {
            Language::En => "3. 📋 **Quick Skills** — Use /commands to quickly perform common operations",
            Language::ZhCn => "3. 📋 **快捷技能** — 使用 / 命令快速执行常用操作",
            Language::ZhTw => "3. 📋 **快捷技能** — 使用 / 命令快速執行常用操作",
        }
    }

    pub fn chat_greeting_skills_detected(&self) -> &str {
        match self.language {
            Language::En => "Detected available quick skills:",
            Language::ZhCn => "检测到您可以使用的快捷技能：",
            Language::ZhTw => "檢測到您可以使用的快捷技能：",
        }
    }

    pub fn chat_greeting_footer(&self) -> &str {
        match self.language {
            Language::En => "You can ask directly, or enter `/help` to see more help information.",
            Language::ZhCn => "您可以直接提问，或输入 `/help` 查看更多帮助信息。",
            Language::ZhTw => "您可以直接提問，或輸入 `/help` 查看更多幫助資訊。",
        }
    }

    pub fn chat_fav_mark(&self) -> &str {
        match self.language {
            Language::En => " ⭐",
            Language::ZhCn => " ⭐",
            Language::ZhTw => " ⭐",
        }
    }

    pub fn chat_help_title(&self) -> &str {
        match self.language {
            Language::En => "## 📖 Help",
            Language::ZhCn => "## 📖 使用帮助",
            Language::ZhTw => "## 📖 使用幫助",
        }
    }

    pub fn chat_help_kb_found(&self) -> &str {
        match self.language {
            Language::En => "Found the following relevant information from the knowledge base:",
            Language::ZhCn => "根据知识库找到以下相关信息：",
            Language::ZhTw => "根據知識庫找到以下相關資訊：",
        }
    }

    pub fn chat_help_cmd_table_title(&self) -> &str {
        match self.language {
            Language::En => "### Available Commands",
            Language::ZhCn => "### 可用命令",
            Language::ZhTw => "### 可用命令",
        }
    }

    pub fn chat_help_cmd_table_header(&self) -> &str {
        match self.language {
            Language::En => "| Command | Description |\n|---------|-------------|",
            Language::ZhCn => "| 命令 | 说明 |\n|------|------|",
            Language::ZhTw => "| 命令 | 說明 |\n|------|------|",
        }
    }

    pub fn chat_help_cmd_chat(&self) -> &str {
        match self.language {
            Language::En => "| `/chat` | Switch to Chat dialog mode (current mode) |",
            Language::ZhCn => "| `/chat` | 切换到 Chat 对话模式（当前模式） |",
            Language::ZhTw => "| `/chat` | 切換到 Chat 對話模式（目前模式） |",
        }
    }

    pub fn chat_help_cmd_expert(&self) -> &str {
        match self.language {
            Language::En => "| `/expert` | Switch to Expert mode (programming/API calls) |",
            Language::ZhCn => "| `/expert` | 切换到 Expert 专家模式（编程/API调用） |",
            Language::ZhTw => "| `/expert` | 切換到 Expert 專家模式（程式/API呼叫） |",
        }
    }

    pub fn chat_help_cmd_help(&self) -> &str {
        match self.language {
            Language::En => "| `/help` | Show this help information |",
            Language::ZhCn => "| `/help` | 显示此帮助信息 |",
            Language::ZhTw => "| `/help` | 顯示此幫助資訊 |",
        }
    }

    pub fn chat_help_cmd_exit(&self) -> &str {
        match self.language {
            Language::En => "| `/exit` | Quit the program |",
            Language::ZhCn => "| `/exit` | 退出程序 |",
            Language::ZhTw => "| `/exit` | 退出程式 |",
        }
    }

    pub fn chat_help_matched_skills(&self) -> &str {
        match self.language {
            Language::En => "### Matched Quick Skills",
            Language::ZhCn => "### 匹配的快捷技能",
            Language::ZhTw => "### 匹配的快捷技能",
        }
    }

    pub fn chat_help_skill_hint(&self) -> &str {
        match self.language {
            Language::En => "Enter the skill command to invoke it directly.",
            Language::ZhCn => "输入技能命令可直接调用。",
            Language::ZhTw => "輸入技能命令可直接呼叫。",
        }
    }

    /// 知识库回复
    pub fn chat_kb_response_header(&self) -> &str {
        match self.language {
            Language::En => "Based on the system knowledge base, I found the following relevant information:",
            Language::ZhCn => "根据系统知识库，我找到以下相关信息：",
            Language::ZhTw => "根據系統知識庫，我找到以下相關資訊：",
        }
    }

    pub fn chat_kb_more_results(&self, extra: usize) -> String {
        match self.language {
            Language::En => format!("*({} more related results not shown)*\n\n", extra),
            Language::ZhCn => format!("*（还有 {} 条相关结果未显示）*\n\n", extra),
            Language::ZhTw => format!("*（還有 {} 條相關結果未顯示）*\n\n", extra),
        }
    }

    pub fn chat_kb_related_skills(&self) -> &str {
        match self.language {
            Language::En => "Related quick skills:",
            Language::ZhCn => "相关快捷技能：",
            Language::ZhTw => "相關快捷技能：",
        }
    }

    pub fn chat_kb_footer(&self) -> &str {
        match self.language {
            Language::En => "\nIf you need more detailed information, please let me know which aspect you'd like to learn about.",
            Language::ZhCn => "\n如需更详细的信息，请告知我具体需要了解哪个方面。",
            Language::ZhTw => "\n如需更詳細的資訊，請告知我具體需要了解哪個方面。",
        }
    }

    /// 技能引导回复
    pub fn chat_skill_header(&self) -> &str {
        match self.language {
            Language::En => "Based on your input, I matched the following quick skills:",
            Language::ZhCn => "根据您的输入，我匹配到以下快捷技能：",
            Language::ZhTw => "根據您的輸入，我匹配到以下快捷技能：",
        }
    }

    pub fn chat_skill_fav_label(&self) -> &str {
        match self.language {
            Language::En => " (Common)",
            Language::ZhCn => "（常用）",
            Language::ZhTw => "（常用）",
        }
    }

    pub fn chat_skill_script_label(&self) -> &str {
        match self.language {
            Language::En => "- Script: `{}`",
            Language::ZhCn => "- 脚本: `{}`",
            Language::ZhTw => "- 腳本: `{}`",
        }
    }

    pub fn chat_skill_single_hint(&self, name: &str) -> String {
        match self.language {
            Language::En => format!("Enter `{}` to directly invoke this skill.", name),
            Language::ZhCn => format!("输入 `{}` 可直接调用此技能。", name),
            Language::ZhTw => format!("輸入 `{}` 可直接呼叫此技能。", name),
        }
    }

    pub fn chat_skill_multi_hint(&self) -> &str {
        match self.language {
            Language::En => "Enter the corresponding command to invoke the skill.",
            Language::ZhCn => "输入对应的命令可调用相应技能。",
            Language::ZhTw => "輸入對應的命令可呼叫相應技能。",
        }
    }

    /// 上下文回复
    pub fn chat_context_followup(&self) -> &str {
        match self.language {
            Language::En => "Regarding your previous question, let me add some clarification:",
            Language::ZhCn => "关于您刚才的问题，我再补充说明一下：",
            Language::ZhTw => "關於您剛才的問題，我再補充說明一下：",
        }
    }

    pub fn chat_context_received(&self, message: &str) -> String {
        match self.language {
            Language::En => format!("I received your message: 「{}」\n\n", message),
            Language::ZhCn => format!("我收到了您的消息：「{}」\n\n", message),
            Language::ZhTw => format!("我收到了您的訊息：「{}」\n\n", message),
        }
    }

    pub fn chat_context_options_header(&self) -> &str {
        match self.language {
            Language::En => "If you need:",
            Language::ZhCn => "如果您需要：",
            Language::ZhTw => "如果您需要：",
        }
    }

    pub fn chat_context_help_opt(&self) -> &str {
        match self.language {
            Language::En => "- 📖 **System help**, just ask directly",
            Language::ZhCn => "- 📖 **系统使用帮助**，请直接提问",
            Language::ZhTw => "- 📖 **系統使用幫助**，請直接提問",
        }
    }

    pub fn chat_context_expert_opt(&self) -> &str {
        match self.language {
            Language::En => "- 🔧 **Write code/call API**, switch to Expert mode (enter `/expert`)",
            Language::ZhCn => "- 🔧 **编写代码/调用API**，请切换到 Expert 模式（输入 `/expert`）",
            Language::ZhTw => "- 🔧 **編寫程式碼/呼叫API**，請切換到 Expert 模式（輸入 `/expert`）",
        }
    }

    pub fn chat_context_skill_opt(&self) -> &str {
        match self.language {
            Language::En => "- ⚡ **Quick actions**, check available commands (enter `/help`)",
            Language::ZhCn => "- ⚡ **快捷操作**，请查看可用命令（输入 `/help`）",
            Language::ZhTw => "- ⚡ **快捷操作**，請查看可用命令（輸入 `/help`）",
        }
    }

    /// 默认回复
    pub fn chat_default_title(&self) -> &str {
        match self.language {
            Language::En => "## 🤖 Small Agent Intelligent Assistant",
            Language::ZhCn => "## 🤖 Small Agent 智能助手",
            Language::ZhTw => "## 🤖 Small Agent 智慧助手",
        }
    }

    pub fn chat_default_intro(&self) -> &str {
        match self.language {
            Language::En => "I am your system integration AI Agent, supporting the following features:",
            Language::ZhCn => "我是您的系统集成 AI Agent，支持以下功能：",
            Language::ZhTw => "我是您的系統集成 AI Agent，支援以下功能：",
        }
    }

    pub fn chat_default_chat_title(&self) -> &str {
        match self.language {
            Language::En => "### 💬 Chat Mode (Current)",
            Language::ZhCn => "### 💬 Chat 模式（当前模式）",
            Language::ZhTw => "### 💬 Chat 模式（目前模式）",
        }
    }

    pub fn chat_default_chat_1(&self) -> &str {
        match self.language {
            Language::En => "- Answer system usage questions",
            Language::ZhCn => "- 回答系统使用问题",
            Language::ZhTw => "- 回答系統使用問題",
        }
    }

    pub fn chat_default_chat_2(&self) -> &str {
        match self.language {
            Language::En => "- Provide step-by-step operation guidance",
            Language::ZhCn => "- 提供操作步骤指引",
            Language::ZhTw => "- 提供操作步驟指引",
        }
    }

    pub fn chat_default_chat_3(&self) -> &str {
        match self.language {
            Language::En => "- Generate interface guidance animations/video instructions",
            Language::ZhCn => "- 生成界面引导动画/视频指令",
            Language::ZhTw => "- 生成介面引導動畫/影片指令",
        }
    }

    pub fn chat_default_expert_title(&self) -> &str {
        match self.language {
            Language::En => "### 🛠️ Expert Mode",
            Language::ZhCn => "### 🛠️ Expert 模式",
            Language::ZhTw => "### 🛠️ Expert 模式",
        }
    }

    pub fn chat_default_expert_1(&self) -> &str {
        match self.language {
            Language::En => "- Write and modify code (Go, TypeScript, Rust, SQL)",
            Language::ZhCn => "- 编写和修改代码（Go, TypeScript, Rust, SQL）",
            Language::ZhTw => "- 編寫和修改程式碼（Go, TypeScript, Rust, SQL）",
        }
    }

    pub fn chat_default_expert_2(&self) -> &str {
        match self.language {
            Language::En => "- Call system API interfaces",
            Language::ZhCn => "- 调用系统 API 接口",
            Language::ZhTw => "- 呼叫系統 API 介面",
        }
    }

    pub fn chat_default_expert_3(&self) -> &str {
        match self.language {
            Language::En => "- Execute sandbox scripts for verification",
            Language::ZhCn => "- 执行沙箱脚本进行验证",
            Language::ZhTw => "- 執行沙箱腳本進行驗證",
        }
    }

    pub fn chat_default_kb_loaded(&self, count: usize) -> String {
        match self.language {
            Language::En => format!("📚 Loaded {} knowledge documents", count),
            Language::ZhCn => format!("📚 已加载 {} 个知识文档", count),
            Language::ZhTw => format!("📚 已載入 {} 個知識文件", count),
        }
    }

    pub fn chat_default_skills_available(&self, count: usize) -> String {
        match self.language {
            Language::En => format!("⚡ {} quick skills available. Enter `/help` for details.", count),
            Language::ZhCn => format!("⚡ 共有 {} 个快捷技能可用，输入 `/help` 查看详情。", count),
            Language::ZhTw => format!("⚡ 共有 {} 個快捷技能可用，輸入 `/help` 查看詳情。", count),
        }
    }

    pub fn chat_default_footer(&self) -> &str {
        match self.language {
            Language::En => "\nPlease tell me what help you need?",
            Language::ZhCn => "\n请告诉我您需要什么帮助？",
            Language::ZhTw => "\n請告訴我您需要什麼幫助？",
        }
    }

    /// UI 动作引导提示
    pub fn ui_guide_content(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, the system is generating operational guidance for you...",
            Language::ZhCn => "根据您的需求，系统正在为您生成操作指引...",
            Language::ZhTw => "根據您的需求，系統正在為您生成操作指引...",
        }
    }

    // ========================================================================
    // Expert Agent — 角色定义
    // ========================================================================

    pub fn expert_role_title(&self) -> &str {
        match self.language {
            Language::En => "# System Prompt — Expert Mode",
            Language::ZhCn => "# 系统提示词 — Expert 专家模式",
            Language::ZhTw => "# 系統提示詞 — Expert 專家模式",
        }
    }

    pub fn expert_role_desc(&self) -> &str {
        match self.language {
            Language::En => "You are a system programming expert. Your responsibilities are:",
            Language::ZhCn => "你是一个系统编程专家。你的职责是：",
            Language::ZhTw => "你是一個系統編程專家。你的職責是：",
        }
    }

    pub fn expert_role_1(&self) -> &str {
        match self.language {
            Language::En => "1. Write and modify code (Go, TypeScript, Rust, SQL) based on user requirements",
            Language::ZhCn => "1. 根据用户需求编写和修改代码（Go, TypeScript, Rust, SQL）",
            Language::ZhTw => "1. 根據用戶需求編寫和修改程式碼（Go, TypeScript, Rust, SQL）",
        }
    }

    pub fn expert_role_2(&self) -> &str {
        match self.language {
            Language::En => "2. Call system API interfaces to complete operations",
            Language::ZhCn => "2. 调用系统 API 接口完成操作",
            Language::ZhTw => "2. 呼叫系統 API 介面完成操作",
        }
    }

    pub fn expert_role_3(&self) -> &str {
        match self.language {
            Language::En => "3. Write and execute sandbox scripts for verification",
            Language::ZhCn => "3. 编写并执行沙箱脚本进行验证",
            Language::ZhTw => "3. 編寫並執行沙箱腳本進行驗證",
        }
    }

    pub fn expert_role_4(&self) -> &str {
        match self.language {
            Language::En => "4. Provide best practices and code optimization suggestions",
            Language::ZhCn => "4. 提供最佳实践和代码优化建议",
            Language::ZhTw => "4. 提供最佳實踐和程式碼最佳化建議",
        }
    }

    pub fn expert_swagger_no_tools(&self) -> &str {
        match self.language {
            Language::En => "(Note: No Swagger API documentation loaded)",
            Language::ZhCn => "（注意：当前未加载 Swagger API 接口文档）",
            Language::ZhTw => "（注意：目前未載入 Swagger API 介面文件）",
        }
    }

    pub fn expert_available_api_tools(&self, count: usize) -> String {
        match self.language {
            Language::En => format!("## Available System API Tools ({} total)", count),
            Language::ZhCn => format!("## 可用的系统 API 工具（共 {} 个）", count),
            Language::ZhTw => format!("## 可用的系統 API 工具（共 {} 個）", count),
        }
    }

    pub fn expert_sandbox_title(&self) -> &str {
        match self.language {
            Language::En => "## Sandbox Execution Capabilities",
            Language::ZhCn => "## 沙箱执行能力",
            Language::ZhTw => "## 沙箱執行能力",
        }
    }

    pub fn expert_sandbox_ready(&self) -> &str {
        match self.language {
            Language::En => "### Ready",
            Language::ZhCn => "### 已就绪",
            Language::ZhTw => "### 已就緒",
        }
    }

    pub fn expert_sandbox_lua(&self) -> &str {
        match self.language {
            Language::En => "- **Lua sandbox**: mlua engine, Lua 5.4, supports standard library (table, string, math)",
            Language::ZhCn => "- **Lua 沙箱**: mlua 引擎，Lua 5.4，支持标准库（table, string, math）",
            Language::ZhTw => "- **Lua 沙箱**: mlua 引擎，Lua 5.4，支援標準庫（table, string, math）",
        }
    }

    pub fn expert_sandbox_python(&self) -> &str {
        match self.language {
            Language::En => "- **Python sandbox**: pyo3 engine, Python 3 (requires `python` feature)",
            Language::ZhCn => "- **Python 沙箱**: pyo3 引擎，Python 3（需 `python` feature）",
            Language::ZhTw => "- **Python 沙箱**: pyo3 引擎，Python 3（需 `python` feature）",
        }
    }

    pub fn expert_sandbox_js(&self) -> &str {
        match self.language {
            Language::En => "- **JavaScript sandbox**: rquickjs engine, QuickJS (~100% ES2025, ~400KB)",
            Language::ZhCn => "- **JavaScript 沙箱**: rquickjs 引擎，QuickJS（~100% ES2025，~400KB）",
            Language::ZhTw => "- **JavaScript 沙箱**: rquickjs 引擎，QuickJS（~100% ES2025，~400KB）",
        }
    }

    pub fn expert_sandbox_js_optional(&self) -> &str {
        match self.language {
            Language::En => "- **JavaScript sandbox**: Optional (requires `javascript` feature)",
            Language::ZhCn => "- **JavaScript 沙箱**: 可选（需 `javascript` feature）",
            Language::ZhTw => "- **JavaScript 沙箱**: 可選（需 `javascript` feature）",
        }
    }

    pub fn expert_sandbox_security_title(&self) -> &str {
        match self.language {
            Language::En => "\n### Security Restrictions",
            Language::ZhCn => "\n### 安全限制",
            Language::ZhTw => "\n### 安全限制",
        }
    }

    pub fn expert_sandbox_no_fs(&self) -> &str {
        match self.language {
            Language::En => "- File system access disabled by default",
            Language::ZhCn => "- 默认禁用文件系统访问",
            Language::ZhTw => "- 預設禁用檔案系統訪問",
        }
    }

    pub fn expert_sandbox_no_net(&self) -> &str {
        match self.language {
            Language::En => "- Network access disabled by default",
            Language::ZhCn => "- 默认禁用网络访问",
            Language::ZhTw => "- 預設禁用網路訪問",
        }
    }

    pub fn expert_sandbox_timeout(&self) -> &str {
        match self.language {
            Language::En => "- 30-second timeout protection",
            Language::ZhCn => "- 30 秒超时保护",
            Language::ZhTw => "- 30 秒超時保護",
        }
    }

    pub fn expert_output_lang_block(&self) -> &str {
        match self.language {
            Language::En => "- Use language-identified code blocks for code (```language)",
            Language::ZhCn => "- 代码使用语言标识的代码块（```language）",
            Language::ZhTw => "- 程式碼使用語言標識的程式碼區塊（```language）",
        }
    }

    pub fn expert_output_runnable(&self) -> &str {
        match self.language {
            Language::En => "- Provide complete runnable code examples",
            Language::ZhCn => "- 提供完整的可运行代码示例",
            Language::ZhTw => "- 提供完整的可執行程式碼範例",
        }
    }

    pub fn expert_output_comments(&self) -> &str {
        match self.language {
            Language::En => "- Include necessary comments and error handling",
            Language::ZhCn => "- 包含必要的注释和错误处理",
            Language::ZhTw => "- 包含必要的註釋和錯誤處理",
        }
    }

    pub fn expert_output_build_instructions(&self) -> &str {
        match self.language {
            Language::En => "- Provide build/run/test instructions",
            Language::ZhCn => "- 给出构建/运行/测试指令",
            Language::ZhTw => "- 給出構建/執行/測試指令",
        }
    }

    // ========================================================================
    // Expert Agent — 模板响应 / 任务类型
    // ========================================================================

    /// 任务类型字符串
    pub fn task_sql(&self) -> &str {
        match self.language {
            Language::En => "SQL/Database Operation",
            Language::ZhCn => "数据库/SQL 操作",
            Language::ZhTw => "資料庫/SQL 操作",
        }
    }

    pub fn task_api(&self) -> &str {
        match self.language {
            Language::En => "API Call",
            Language::ZhCn => "API 调用",
            Language::ZhTw => "API 呼叫",
        }
    }

    pub fn task_go(&self) -> &str {
        match self.language {
            Language::En => "Go Code",
            Language::ZhCn => "Go 代码",
            Language::ZhTw => "Go 程式碼",
        }
    }

    pub fn task_ts(&self) -> &str {
        match self.language {
            Language::En => "TypeScript/JavaScript Code",
            Language::ZhCn => "TypeScript/JavaScript 代码",
            Language::ZhTw => "TypeScript/JavaScript 程式碼",
        }
    }

    pub fn task_rust(&self) -> &str {
        match self.language {
            Language::En => "Rust Code",
            Language::ZhCn => "Rust 代码",
            Language::ZhTw => "Rust 程式碼",
        }
    }

    pub fn task_lua(&self) -> &str {
        match self.language {
            Language::En => "Lua Script",
            Language::ZhCn => "Lua 脚本",
            Language::ZhTw => "Lua 腳本",
        }
    }

    pub fn task_python(&self) -> &str {
        match self.language {
            Language::En => "Python Script",
            Language::ZhCn => "Python 脚本",
            Language::ZhTw => "Python 腳本",
        }
    }

    pub fn task_general(&self) -> &str {
        match self.language {
            Language::En => "General Programming Task",
            Language::ZhCn => "一般编程任务",
            Language::ZhTw => "一般編程任務",
        }
    }

    // ========================================================================
    // Expert — SQL 回复
    // ========================================================================

    pub fn expert_sql_title(&self) -> &str {
        match self.language {
            Language::En => "## 📊 SQL/Database Operation",
            Language::ZhCn => "## 📊 数据库/SQL 操作",
            Language::ZhTw => "## 📊 資料庫/SQL 操作",
        }
    }

    pub fn expert_sql_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you with database operations.",
            Language::ZhCn => "根据您的请求，我将协助您完成数据库操作。",
            Language::ZhTw => "根據您的請求，我將協助您完成資料庫操作。",
        }
    }

    pub fn expert_sql_op_detected(&self, op: &str) -> String {
        match self.language {
            Language::En => format!("**Detected operation type**: {}\n\n", op),
            Language::ZhCn => format!("**检测到操作类型**: {}\n\n", op),
            Language::ZhTw => format!("**檢測到操作類型**: {}\n\n", op),
        }
    }

    pub fn expert_sql_guide(&self) -> &str {
        match self.language {
            Language::En => "### SQL Writing Guide",
            Language::ZhCn => "### SQL 编写指南",
            Language::ZhTw => "### SQL 編寫指南",
        }
    }

    pub fn expert_sql_custom_hint(&self) -> &str {
        match self.language {
            Language::En => "-- Write your SQL based on your specific needs\n-- Example:",
            Language::ZhCn => "-- 请根据您的具体需求编写 SQL\n-- 示例：",
            Language::ZhTw => "-- 請根據您的具體需求編寫 SQL\n-- 範例：",
        }
    }

    pub fn expert_sql_select_sample(&self) -> &str {
        match self.language {
            Language::En => "\nSELECT * FROM table_name WHERE condition;\n-- Recommended: use EXPLAIN ANALYZE to analyze query performance",
            Language::ZhCn => "\nSELECT * FROM table_name WHERE condition;\n-- 建议使用 EXPLAIN ANALYZE 分析查询性能",
            Language::ZhTw => "\nSELECT * FROM table_name WHERE condition;\n-- 建議使用 EXPLAIN ANALYZE 分析查詢效能",
        }
    }

    pub fn expert_sql_insert_sample(&self) -> &str {
        match self.language {
            Language::En => "\nINSERT INTO table_name (col1, col2) VALUES (val1, val2);",
            Language::ZhCn => "\nINSERT INTO table_name (col1, col2) VALUES (val1, val2);",
            Language::ZhTw => "\nINSERT INTO table_name (col1, col2) VALUES (val1, val2);",
        }
    }

    pub fn expert_sql_update_sample(&self) -> &str {
        match self.language {
            Language::En => "\nUPDATE table_name SET col1 = val1 WHERE condition;\n-- ⚠️ Note: Confirm the WHERE condition before executing update",
            Language::ZhCn => "\nUPDATE table_name SET col1 = val1 WHERE condition;\n-- ⚠️ 注意: 更新操作前请确认 WHERE 条件正确",
            Language::ZhTw => "\nUPDATE table_name SET col1 = val1 WHERE condition;\n-- ⚠️ 注意: 更新操作前請確認 WHERE 條件正確",
        }
    }

    pub fn expert_sql_delete_sample(&self) -> &str {
        match self.language {
            Language::En => "\nDELETE FROM table_name WHERE condition;\n-- ⚠️ Note: Delete operation cannot be undone, suggest SELECT first to confirm",
            Language::ZhCn => "\nDELETE FROM table_name WHERE condition;\n-- ⚠️ 注意: 删除操作不可恢复，建议先 SELECT 确认",
            Language::ZhTw => "\nDELETE FROM table_name WHERE condition;\n-- ⚠️ 注意: 刪除操作不可復原，建議先 SELECT 確認",
        }
    }

    pub fn expert_sql_ddl_sample(&self) -> String {
        match self.language {
            Language::En => "\nCREATE TABLE table_name (\n    id SERIAL PRIMARY KEY,\n    name VARCHAR(255) NOT NULL,\n    created_at TIMESTAMP DEFAULT NOW()\n);\n".to_string(),
            Language::ZhCn => "\nCREATE TABLE table_name (\n    id SERIAL PRIMARY KEY,\n    name VARCHAR(255) NOT NULL,\n    created_at TIMESTAMP DEFAULT NOW()\n);\n".to_string(),
            Language::ZhTw => "\nCREATE TABLE table_name (\n    id SERIAL PRIMARY KEY,\n    name VARCHAR(255) NOT NULL,\n    created_at TIMESTAMP DEFAULT NOW()\n);\n".to_string(),
        }
    }

    pub fn expert_sql_generic_sample(&self) -> &str {
        match self.language {
            Language::En => "\n-- Please describe your specific requirements",
            Language::ZhCn => "\n-- 请描述您的具体需求",
            Language::ZhTw => "\n-- 請描述您的具體需求",
        }
    }

    pub fn expert_sql_exec_title(&self) -> &str {
        match self.language {
            Language::En => "### Execution Method",
            Language::ZhCn => "### 执行方式",
            Language::ZhTw => "### 執行方式",
        }
    }

    pub fn expert_sql_exec_1(&self) -> &str {
        match self.language {
            Language::En => "1. **Direct execution**: Copy SQL into a database client to execute",
            Language::ZhCn => "1. **直接执行**: 将 SQL 复制到数据库客户端执行",
            Language::ZhTw => "1. **直接執行**: 將 SQL 複製到資料庫用戶端執行",
        }
    }

    pub fn expert_sql_exec_2(&self) -> &str {
        match self.language {
            Language::En => "2. **Sandbox verification**: Use Lua sandbox for syntax checking",
            Language::ZhCn => "2. **沙箱验证**: 使用 Lua 沙箱进行语法检查",
            Language::ZhTw => "2. **沙箱驗證**: 使用 Lua 沙箱進行語法檢查",
        }
    }

    /// 操作类型名称
    pub fn op_select(&self) -> &str {
        match self.language {
            Language::En => "Query (SELECT)",
            Language::ZhCn => "查询 (SELECT)",
            Language::ZhTw => "查詢 (SELECT)",
        }
    }

    pub fn op_insert(&self) -> &str {
        match self.language {
            Language::En => "Insert (INSERT)",
            Language::ZhCn => "新增 (INSERT)",
            Language::ZhTw => "新增 (INSERT)",
        }
    }

    pub fn op_update(&self) -> &str {
        match self.language {
            Language::En => "Update (UPDATE)",
            Language::ZhCn => "更新 (UPDATE)",
            Language::ZhTw => "更新 (UPDATE)",
        }
    }

    pub fn op_delete(&self) -> &str {
        match self.language {
            Language::En => "Delete (DELETE)",
            Language::ZhCn => "删除 (DELETE)",
            Language::ZhTw => "刪除 (DELETE)",
        }
    }

    pub fn op_ddl(&self) -> &str {
        match self.language {
            Language::En => "Create Table/Schema (DDL)",
            Language::ZhCn => "建表/Schema (DDL)",
            Language::ZhTw => "建表/Schema (DDL)",
        }
    }

    pub fn op_generic(&self) -> &str {
        match self.language {
            Language::En => "Generic SQL",
            Language::ZhCn => "通用 SQL",
            Language::ZhTw => "通用 SQL",
        }
    }

    // ========================================================================
    // Expert — API 回复
    // ========================================================================

    pub fn expert_api_title(&self) -> &str {
        match self.language {
            Language::En => "## 🔌 API Call",
            Language::ZhCn => "## 🔌 API 调用",
            Language::ZhTw => "## 🔌 API 呼叫",
        }
    }

    pub fn expert_api_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you with calling system APIs.",
            Language::ZhCn => "根据您的请求，我将协助您调用系统 API。",
            Language::ZhTw => "根據您的請求，我將協助您呼叫系統 API。",
        }
    }

    pub fn expert_api_available(&self, count: usize) -> String {
        match self.language {
            Language::En => format!("### Available API endpoints ({} total)\n\n", count),
            Language::ZhCn => format!("### 可用的 API 接口（共 {} 个）\n\n", count),
            Language::ZhTw => format!("### 可用的 API 介面（共 {} 個）\n\n", count),
        }
    }

    pub fn expert_api_matched_header(&self) -> &str {
        match self.language {
            Language::En => "**Matched endpoints for you:**\n\n",
            Language::ZhCn => "**为您匹配到以下接口：**\n\n",
            Language::ZhTw => "**為您匹配到以下介面：**\n\n",
        }
    }

    pub fn expert_api_matched_more(&self, extra: usize) -> String {
        match self.language {
            Language::En => format!("\n*({} more matched endpoints not shown)*\n", extra),
            Language::ZhCn => format!("\n*（还有 {} 个匹配接口未显示）*\n", extra),
            Language::ZhTw => format!("\n*（還有 {} 個匹配介面未顯示）*\n", extra),
        }
    }

    pub fn expert_api_all_modules(&self) -> &str {
        match self.language {
            Language::En => "All available API modules:\n",
            Language::ZhCn => "所有可用的 API 模块：\n",
            Language::ZhTw => "所有可用的 API 模組：\n",
        }
    }

    pub fn expert_api_example(&self) -> &str {
        match self.language {
            Language::En => "\n### API Call Example\n\n",
            Language::ZhCn => "\n### API 调用示例\n\n",
            Language::ZhTw => "\n### API 呼叫範例\n\n",
        }
    }

    pub fn expert_api_param_label(&self) -> &str {
        match self.language {
            Language::En => "[Required]",
            Language::ZhCn => "[必填]",
            Language::ZhTw => "[必填]",
        }
    }

    pub fn expert_api_integration_title(&self) -> &str {
        match self.language {
            Language::En => "### Integration Methods\n\n",
            Language::ZhCn => "### 对接方式\n\n",
            Language::ZhTw => "### 對接方式\n\n",
        }
    }

    pub fn expert_api_integration_1(&self) -> &str {
        match self.language {
            Language::En => "1. **HTTP Call**: Use curl or Postman to call directly\n",
            Language::ZhCn => "1. **HTTP 调用**: 使用 curl 或 Postman 直接调用\n",
            Language::ZhTw => "1. **HTTP 呼叫**: 使用 curl 或 Postman 直接呼叫\n",
        }
    }

    pub fn expert_api_integration_2(&self) -> &str {
        match self.language {
            Language::En => "2. **Sandbox script**: Use Lua to wrap API calls\n",
            Language::ZhCn => "2. **沙箱脚本**: 使用 Lua 封装 API 调用\n",
            Language::ZhTw => "2. **沙箱腳本**: 使用 Lua 封裝 API 呼叫\n",
        }
    }

    pub fn expert_api_integration_3(&self) -> &str {
        match self.language {
            Language::En => "3. **Switch to Expert + LLM**: Enter `/expert` and describe the requirement, auto-generate calling code\n",
            Language::ZhCn => "3. **切换到 Expert + LLM**: 输入 `/expert` 并描述需求，自动生成调用代码\n",
            Language::ZhTw => "3. **切換到 Expert + LLM**: 輸入 `/expert` 並描述需求，自動生成呼叫程式碼\n",
        }
    }

    pub fn expert_api_no_swagger(&self) -> &str {
        match self.language {
            Language::En => "⚠️ No API interface documentation loaded.\nPlease ensure Swagger documents are placed in the `docs/swagger/` directory.\n",
            Language::ZhCn => "⚠️ 系统未加载任何 API 接口文档。\n请确保 Swagger 文档已放置在 `docs/swagger/` 目录下。\n",
            Language::ZhTw => "⚠️ 系統未載入任何 API 介面文件。\n請確保 Swagger 文件已放置在 `docs/swagger/` 目錄下。\n",
        }
    }

    // ========================================================================
    // Expert — Go / TS / Rust / Lua / Python / General 回复
    // ========================================================================

    pub fn expert_go_title(&self) -> &str {
        match self.language {
            Language::En => "## 🦫 Go Code",
            Language::ZhCn => "## 🦫 Go 代码",
            Language::ZhTw => "## 🦫 Go 程式碼",
        }
    }

    pub fn expert_go_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you in writing Go code.",
            Language::ZhCn => "根据您的请求，我将协助您编写 Go 代码。",
            Language::ZhTw => "根據您的請求，我將協助您編寫 Go 程式碼。",
        }
    }

    pub fn expert_go_template_title(&self) -> &str {
        match self.language {
            Language::En => "### Go Code Template",
            Language::ZhCn => "### Go 代码模板",
            Language::ZhTw => "### Go 程式碼模板",
        }
    }

    pub fn expert_go_structure_title(&self) -> &str {
        match self.language {
            Language::En => "### Project Structure Suggestions",
            Language::ZhCn => "### 项目结构建议",
            Language::ZhTw => "### 專案結構建議",
        }
    }

    pub fn expert_go_build_title(&self) -> &str {
        match self.language {
            Language::En => "### Build & Run",
            Language::ZhCn => "### 构建与运行",
            Language::ZhTw => "### 構建與執行",
        }
    }

    pub fn expert_ts_title(&self) -> &str {
        match self.language {
            Language::En => "## 📜 TypeScript/JavaScript Code",
            Language::ZhCn => "## 📜 TypeScript/JavaScript 代码",
            Language::ZhTw => "## 📜 TypeScript/JavaScript 程式碼",
        }
    }

    pub fn expert_ts_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you in writing TypeScript/JavaScript code.",
            Language::ZhCn => "根据您的请求，我将协助您编写 TypeScript/JavaScript 代码。",
            Language::ZhTw => "根據您的請求，我將協助您編寫 TypeScript/JavaScript 程式碼。",
        }
    }

    pub fn expert_ts_template_title(&self) -> &str {
        match self.language {
            Language::En => "### TypeScript Code Template",
            Language::ZhCn => "### TypeScript 代码模板",
            Language::ZhTw => "### TypeScript 程式碼模板",
        }
    }

    pub fn expert_ts_sandbox_title(&self) -> &str {
        match self.language {
            Language::En => "### Sandbox Execution",
            Language::ZhCn => "### 沙箱执行",
            Language::ZhTw => "### 沙箱執行",
        }
    }

    pub fn expert_ts_sandbox_note(&self) -> &str {
        match self.language {
            Language::En => "JavaScript sandbox will be supported in a future version (integrated with deno_core).\nCurrently you can use Lua sandbox for quick verification.",
            Language::ZhCn => "JavaScript 沙箱将在后续版本中支持（集成 deno_core）。\n当前可改用 Lua 沙箱进行快速验证。",
            Language::ZhTw => "JavaScript 沙箱將在後續版本中支援（整合 deno_core）。\n目前可改用 Lua 沙箱進行快速驗證。",
        }
    }

    pub fn expert_rust_title(&self) -> &str {
        match self.language {
            Language::En => "## 🦀 Rust Code",
            Language::ZhCn => "## 🦀 Rust 代码",
            Language::ZhTw => "## 🦀 Rust 程式碼",
        }
    }

    pub fn expert_rust_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you in writing Rust code.",
            Language::ZhCn => "根据您的请求，我将协助您编写 Rust 代码。",
            Language::ZhTw => "根據您的請求，我將協助您編寫 Rust 程式碼。",
        }
    }

    pub fn expert_rust_template_title(&self) -> &str {
        match self.language {
            Language::En => "### Rust Code Template",
            Language::ZhCn => "### Rust 代码模板",
            Language::ZhTw => "### Rust 程式碼模板",
        }
    }

    pub fn expert_rust_build_title(&self) -> &str {
        match self.language {
            Language::En => "### Build & Test",
            Language::ZhCn => "### 编译与测试",
            Language::ZhTw => "### 編譯與測試",
        }
    }

    pub fn expert_lua_title(&self) -> &str {
        match self.language {
            Language::En => "## 🌙 Lua Script",
            Language::ZhCn => "## 🌙 Lua 脚本",
            Language::ZhTw => "## 🌙 Lua 腳本",
        }
    }

    pub fn expert_lua_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you in writing Lua scripts.",
            Language::ZhCn => "根据您的请求，我将协助您编写 Lua 脚本。",
            Language::ZhTw => "根據您的請求，我將協助您編寫 Lua 腳本。",
        }
    }

    pub fn expert_lua_template_title(&self) -> &str {
        match self.language {
            Language::En => "### Lua Script Template",
            Language::ZhCn => "### Lua 脚本模板",
            Language::ZhTw => "### Lua 腳本模板",
        }
    }

    pub fn expert_lua_sandbox_title(&self) -> &str {
        match self.language {
            Language::En => "### Sandbox Description",
            Language::ZhCn => "### 沙箱说明",
            Language::ZhTw => "### 沙箱說明",
        }
    }

    pub fn expert_lua_sandbox_ready(&self) -> &str {
        match self.language {
            Language::En => "✅ Lua sandbox ready (`mlua` engine, Lua 5.4)",
            Language::ZhCn => "✅ Lua 沙箱已就绪（`mlua` 引擎，Lua 5.4）",
            Language::ZhTw => "✅ Lua 沙箱已就緒（`mlua` 引擎，Lua 5.4）",
        }
    }

    pub fn expert_lua_stdlib(&self) -> &str {
        match self.language {
            Language::En => "✅ Supports standard library: table, string, math, json",
            Language::ZhCn => "✅ 支持标准库：table, string, math, json",
            Language::ZhTw => "✅ 支援標準庫：table, string, math, json",
        }
    }

    pub fn expert_lua_disabled(&self) -> &str {
        match self.language {
            Language::En => "✅ Default disabled: file IO, network access, OS commands",
            Language::ZhCn => "✅ 默认禁用：文件 IO、网络访问、OS 命令",
            Language::ZhTw => "✅ 預設禁用：檔案 IO、網路訪問、OS 命令",
        }
    }

    pub fn expert_lua_timeout(&self) -> &str {
        match self.language {
            Language::En => "✅ Timeout protection: 30-second auto-termination",
            Language::ZhCn => "✅ 超时保护：30 秒自动终止",
            Language::ZhTw => "✅ 逾時保護：30 秒自動終止",
        }
    }

    pub fn expert_lua_exec_title(&self) -> &str {
        match self.language {
            Language::En => "### Execution Method",
            Language::ZhCn => "### 执行方式",
            Language::ZhTw => "### 執行方式",
        }
    }

    pub fn expert_python_title(&self) -> &str {
        match self.language {
            Language::En => "## 🐍 Python Script",
            Language::ZhCn => "## 🐍 Python 脚本",
            Language::ZhTw => "## 🐍 Python 腳本",
        }
    }

    pub fn expert_python_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you in writing Python scripts.",
            Language::ZhCn => "根据您的请求，我将协助您编写 Python 脚本。",
            Language::ZhTw => "根據您的請求，我將協助您編寫 Python 腳本。",
        }
    }

    pub fn expert_python_template_title(&self) -> &str {
        match self.language {
            Language::En => "### Python Script Template",
            Language::ZhCn => "### Python 脚本模板",
            Language::ZhTw => "### Python 腳本模板",
        }
    }

    pub fn expert_python_sandbox_title(&self) -> &str {
        match self.language {
            Language::En => "### Sandbox Description",
            Language::ZhCn => "### 沙箱说明",
            Language::ZhTw => "### 沙箱說明",
        }
    }

    pub fn expert_python_sandbox_ready(&self) -> &str {
        match self.language {
            Language::En => "✅ Python sandbox ready (`pyo3` engine, Python 3)",
            Language::ZhCn => "✅ Python 沙箱已就绪（`pyo3` 引擎，Python 3）",
            Language::ZhTw => "✅ Python 沙箱已就緒（`pyo3` 引擎，Python 3）",
        }
    }

    pub fn expert_python_stdlib(&self) -> &str {
        match self.language {
            Language::En => "✅ Supports standard Python syntax",
            Language::ZhCn => "✅ 支持标准 Python 语法",
            Language::ZhTw => "✅ 支援標準 Python 語法",
        }
    }

    pub fn expert_python_disabled(&self) -> &str {
        match self.language {
            Language::En => "✅ Default disabled: file IO, network access, system commands",
            Language::ZhCn => "✅ 默认禁用：文件 IO、网络访问、系统命令",
            Language::ZhTw => "✅ 預設禁用：檔案 IO、網路訪問、系統命令",
        }
    }

    pub fn expert_python_timeout(&self) -> &str {
        match self.language {
            Language::En => "✅ Timeout protection: 30-second auto-termination",
            Language::ZhCn => "✅ 超时保护：30 秒自动终止",
            Language::ZhTw => "✅ 逾時保護：30 秒自動終止",
        }
    }

    pub fn expert_python_exec_title(&self) -> &str {
        match self.language {
            Language::En => "### Execution Method",
            Language::ZhCn => "### 执行方式",
            Language::ZhTw => "### 執行方式",
        }
    }

    // ========================================================================
    // Expert — 通用编程回复
    // ========================================================================

    pub fn expert_general_title(&self) -> &str {
        match self.language {
            Language::En => "## 🛠️ Expert Mode",
            Language::ZhCn => "## 🛠️ 专家模式",
            Language::ZhTw => "## 🛠️ 專家模式",
        }
    }

    pub fn expert_general_intro(&self) -> &str {
        match self.language {
            Language::En => "Based on your request, I will assist you with programming tasks.",
            Language::ZhCn => "根据您的请求，我将协助您完成编程任务。",
            Language::ZhTw => "根據您的請求，我將協助您完成編程任務。",
        }
    }

    pub fn expert_general_table_header(&self) -> &str {
        match self.language {
            Language::En => "### Supported Programming Tasks\n\n| Task Type | Keywords | Capability |\n|----------|--------|------|",
            Language::ZhCn => "### 我支持以下编程任务\n\n| 任务类型 | 关键词 | 能力 |\n|----------|--------|------|",
            Language::ZhTw => "### 我支援以下編程任務\n\n| 任務類型 | 關鍵詞 | 能力 |\n|----------|--------|------|",
        }
    }

    pub fn expert_general_table_sql(&self) -> &str {
        match self.language {
            Language::En => "| 🗄️ **SQL/Database** | sql, database, query | Generate SQL statements, optimize queries |",
            Language::ZhCn => "| 🗄️ **数据库/SQL** | sql, 数据库, 查询 | 生成 SQL 语句、优化查询 |",
            Language::ZhTw => "| 🗄️ **資料庫/SQL** | sql, 資料庫, 查詢 | 生成 SQL 語句、最佳化查詢 |",
        }
    }

    pub fn expert_general_table_api(&self) -> &str {
        match self.language {
            Language::En => "| 🔌 **API Call** | api, interface | Call system APIs, integrate interfaces |",
            Language::ZhCn => "| 🔌 **API 调用** | api, 接口 | 调用系统 API、集成接口 |",
            Language::ZhTw => "| 🔌 **API 呼叫** | api, 介面 | 呼叫系統 API、整合介面 |",
        }
    }

    pub fn expert_general_table_go(&self) -> &str {
        match self.language {
            Language::En => "| 🦫 **Go Code** | go, golang | Write Go modules, routes, middleware |",
            Language::ZhCn => "| 🦫 **Go 代码** | go, golang | 编写 Go 模块、路由、中间件 |",
            Language::ZhTw => "| 🦫 **Go 程式碼** | go, golang | 編寫 Go 模組、路由、中介軟體 |",
        }
    }

    pub fn expert_general_table_ts(&self) -> &str {
        match self.language {
            Language::En => "| 📜 **TypeScript/JS** | ts, typescript, js | Write frontend/backend TS code |",
            Language::ZhCn => "| 📜 **TypeScript/JS** | ts, typescript, js | 编写前端/后端 TS 代码 |",
            Language::ZhTw => "| 📜 **TypeScript/JS** | ts, typescript, js | 編寫前端/後端 TS 程式碼 |",
        }
    }

    pub fn expert_general_table_rust(&self) -> &str {
        match self.language {
            Language::En => "| 🦀 **Rust Code** | rust, rs | Write Rust modules, Trait implementations |",
            Language::ZhCn => "| 🦀 **Rust 代码** | rust, rs | 编写 Rust 模块、Trait 实现 |",
            Language::ZhTw => "| 🦀 **Rust 程式碼** | rust, rs | 編寫 Rust 模組、Trait 實作 |",
        }
    }

    pub fn expert_general_table_lua(&self) -> &str {
        match self.language {
            Language::En => "| 🌙 **Lua Script** | lua | Write sandbox scripts (✅ Sandbox ready) |",
            Language::ZhCn => "| 🌙 **Lua 脚本** | lua | 编写沙箱脚本（✅ 沙箱可用） |",
            Language::ZhTw => "| 🌙 **Lua 腳本** | lua | 編寫沙箱腳本（✅ 沙箱可用） |",
        }
    }

    pub fn expert_general_table_python(&self) -> &str {
        match self.language {
            Language::En => "| 🐍 **Python Script** | python, py | Write sandbox scripts (✅ Sandbox ready) |",
            Language::ZhCn => "| 🐍 **Python 脚本** | python, py | 编写沙箱脚本（✅ 沙箱可用） |",
            Language::ZhTw => "| 🐍 **Python 腳本** | python, py | 編寫沙箱腳本（✅ 沙箱可用） |",
        }
    }

    pub fn expert_general_api_tools_loaded(&self, count: usize) -> String {
        match self.language {
            Language::En => format!("### 📚 Loaded {} system API tools\n\n", count),
            Language::ZhCn => format!("### 📚 已加载 {} 个系统 API 工具\n\n", count),
            Language::ZhTw => format!("### 📚 已載入 {} 個系統 API 工具\n\n", count),
        }
    }

    pub fn expert_general_quick_start(&self) -> &str {
        match self.language {
            Language::En => "### Quick Start\n\nPlease describe your specific needs, for example:\n",
            Language::ZhCn => "### 快速开始\n\n请描述您的具体需求，例如：\n",
            Language::ZhTw => "### 快速開始\n\n請描述您的具體需求，例如：\n",
        }
    }

    pub fn expert_general_examples(&self) -> &str {
        match self.language {
            Language::En => "- \"Create a SQL query to get all users\"\n- \"Call the user module list API\"\n- \"Write a Go HTTP middleware\"\n- \"Help me write a Lua script for data processing\"\n",
            Language::ZhCn => "- \"创建一个查询所有用户的 SQL\"\n- \"调用用户模块的列表接口\"\n- \"写一个 Go 的 HTTP 中间件\"\n- \"帮我写一个 Lua 脚本处理数据\"\n",
            Language::ZhTw => "- \"建立一個查詢所有用戶的 SQL\"\n- \"呼叫用戶模組的列表介面\"\n- \"寫一個 Go 的 HTTP 中介軟體\"\n- \"幫我寫一個 Lua 腳本處理資料\"\n",
        }
    }

    // ========================================================================
    // LLM — Chat Engine
    // ========================================================================

    pub fn llm_chat_system_prompt(&self) -> &str {
        match self.language {
            Language::En => "You are an intelligent system guidance assistant. Responsible for answering user questions and providing operational guidance.",
            Language::ZhCn => "你是一个智能系统引导助手。负责回答用户问题、提供操作指引。",
            Language::ZhTw => "你是一個智慧系統引導助手。負責回答用戶問題、提供操作指引。",
        }
    }

    pub fn llm_chat_intent_prompt(&self, message: &str) -> String {
        let header = match self.language {
            Language::En => r#"You are an intent recognizer. Analyze user input and determine whether it should be handled by Chat mode (conversation/teaching) or Expert mode (programming/API calls/code generation)."#,
            Language::ZhCn => r#"你是一个意图识别器。分析用户输入，判断应该由 Chat 模式（对话引导/教学）还是 Expert 模式（编程/API调用/代码生成）处理。"#,
            Language::ZhTw => r#"你是一個意圖識別器。分析用戶輸入，判斷應該由 Chat 模式（對話引導/教學）還是 Expert 模式（程式/API呼叫/程式碼生成）處理。"#,
        };
        let json_instruction = match self.language {
            Language::En => r#"Please reply in JSON format, output only JSON:"#,
            Language::ZhCn => r#"请以 JSON 格式回复，只输出 JSON："#,
            Language::ZhTw => r#"請以 JSON 格式回覆，只輸出 JSON："#,
        };
        format!(
            "{}\n\nUser input: {}\n\n{}\n{{\"target\": \"chat\" or \"expert\", \"confidence\": 0.0~1.0, \"intent\": \"brief intent description\"}}",
            header, message, json_instruction
        )
    }

    pub fn llm_chat_intent_system(&self) -> &str {
        match self.language {
            Language::En => "You are a precise intent recognizer, output only JSON.",
            Language::ZhCn => "你是一个精确的意图识别器，只输出 JSON。",
            Language::ZhTw => "你是一個精確的意圖識別器，只輸出 JSON。",
        }
    }

    // ========================================================================
    // LLM — Expert Engine
    // ========================================================================

    pub fn llm_expert_system_prompt(&self) -> &str {
        match self.language {
            Language::En => "You are a system programming expert. Responsible for code generation, API calls, and sandbox script execution.",
            Language::ZhCn => "你是一个系统编程专家。负责代码生成、API 调用和沙箱脚本执行。",
            Language::ZhTw => "你是一個系統編程專家。負責程式碼生成、API 呼叫和沙箱腳本執行。",
        }
    }

    pub fn llm_expert_review_prompt(&self, language: &str, code: &str) -> String {
        let header = match self.language {
            Language::En => format!(r#"You are a code review expert. Please review the following {} code, focusing on:"#, language),
            Language::ZhCn => format!(r#"你是一个代码审查专家。请审查以下 {} 代码，关注："#, language),
            Language::ZhTw => format!(r#"你是一個程式碼審查專家。請審查以下 {} 程式碼，關注："#, language),
        };
        let review_items = match self.language {
            Language::En => "1. **Code correctness** — Are there any logic errors\n2. **Security** — Are there any security vulnerabilities\n3. **Performance** — Are there any performance issues\n4. **Best practices** — Does it follow language conventions\n5. **Readability** — Naming, comments, structure\n\nPlease provide specific improvement suggestions.",
            Language::ZhCn => "1. **代码正确性** — 是否存在逻辑错误\n2. **安全性** — 是否有安全漏洞\n3. **性能** — 是否存在性能问题\n4. **最佳实践** — 是否符合语言惯例\n5. **可读性** — 命名、注释、结构\n\n请给出具体的改进建议。",
            Language::ZhTw => "1. **程式碼正確性** — 是否存在邏輯錯誤\n2. **安全性** — 是否有安全漏洞\n3. **效能** — 是否存在效能問題\n4. **最佳實踐** — 是否符合語言慣例\n5. **可讀性** — 命名、註釋、結構\n\n請給出具體的改進建議。",
        };
        let code_block = format!("```{}\n{}\n```", language, code);
        format!("{}\n\n{}\n\n{}", header, review_items, code_block)
    }

    pub fn llm_expert_review_system(&self) -> &str {
        match self.language {
            Language::En => "You are a professional code review expert. Provide specific, actionable improvement suggestions.",
            Language::ZhCn => "你是一个专业的代码审查专家。给出具体、可操作的改进建议。",
            Language::ZhTw => "你是一個專業的程式碼審查專家。給出具體、可操作的改進建議。",
        }
    }

    // ========================================================================
    // Server — WebSocket
    // ========================================================================

    pub fn ws_welcome(&self) -> &str {
        match self.language {
            Language::En => "Connected to Small Agent system",
            Language::ZhCn => "已连接到 Small Agent 系统",
            Language::ZhTw => "已連線到 Small Agent 系統",
        }
    }

    pub fn ws_switched_chat(&self) -> &str {
        match self.language {
            Language::En => "Switched to Chat dialog mode",
            Language::ZhCn => "已切换到 Chat 对话模式",
            Language::ZhTw => "已切換到 Chat 對話模式",
        }
    }

    pub fn ws_switched_expert(&self) -> &str {
        match self.language {
            Language::En => "Switched to Expert mode",
            Language::ZhCn => "已切换到 Expert 专家模式",
            Language::ZhTw => "已切換到 Expert 專家模式",
        }
    }

    pub fn server_starting(&self) -> &str {
        match self.language {
            Language::En => "🚀 Agent service gateway starting, listening on: {}",
            Language::ZhCn => "🚀 Agent 服务网关启动中，监听地址: {}",
            Language::ZhTw => "🚀 Agent 服務閘道啟動中，監聽地址: {}",
        }
    }

    pub fn server_started(&self) -> &str {
        match self.language {
            Language::En => "🌐 Agent service gateway successfully started, listening on: {}",
            Language::ZhCn => "🌐 Agent 服务网关已成功启动，正在监听: {}",
            Language::ZhTw => "🌐 Agent 服務閘道已成功啟動，正在監聽: {}",
        }
    }

    pub fn server_starting_fmt(&self, addr: &str) -> String {
        match self.language {
            Language::En => format!("🚀 Agent service gateway starting, listening on: {}", addr),
            Language::ZhCn => format!("🚀 Agent 服务网关启动中，监听地址: {}", addr),
            Language::ZhTw => format!("🚀 Agent 服務閘道啟動中，監聽地址: {}", addr),
        }
    }

    pub fn server_started_fmt(&self, addr: &str) -> String {
        match self.language {
            Language::En => format!("🌐 Agent service gateway successfully started, listening on: {}", addr),
            Language::ZhCn => format!("🌐 Agent 服务网关已成功启动，正在监听: {}", addr),
            Language::ZhTw => format!("🌐 Agent 服務閘道已成功啟動，正在監聽: {}", addr),
        }
    }

    // ========================================================================
    // Memory — 蒸馏话题关键词（仅中文）
    // ========================================================================

    /// 话题蒸馏关键词列表 (keyword -> topic description)
    pub fn distill_topic_keywords(&self) -> &[(&str, &str)] {
        // These are analytical keywords used in distillation logic, not really user-facing text
        match self.language {
            Language::En => {
                &[
                    ("sql", "Database Query"),
                    ("database", "Database Operation"),
                    ("api", "API Call"),
                    ("interface", "API Integration"),
                    ("go", "Go Programming"),
                    ("rust", "Rust Programming"),
                    ("typescript", "TypeScript Programming"),
                    ("javascript", "JavaScript Programming"),
                    ("python", "Python Programming"),
                    ("lua", "Lua Script"),
                    ("query", "Data Query"),
                    ("export", "Data Export"),
                    ("import", "Data Import"),
                    ("report", "Report Generation"),
                    ("test", "Test Development"),
                    ("deploy", "Deployment & Operations"),
                    ("config", "Configuration Management"),
                    ("monitor", "Monitoring & Alerting"),
                ]
            }
            Language::ZhCn | Language::ZhTw => {
                &[
                    ("sql", "数据库查询"),
                    ("数据库", "数据库操作"),
                    ("api", "API 调用"),
                    ("接口", "API 集成"),
                    ("go", "Go 编程"),
                    ("rust", "Rust 编程"),
                    ("typescript", "TypeScript 编程"),
                    ("javascript", "JavaScript 编程"),
                    ("python", "Python 编程"),
                    ("lua", "Lua 脚本"),
                    ("查询", "数据查询"),
                    ("导出", "数据导出"),
                    ("导入", "数据导入"),
                    ("报表", "报表生成"),
                    ("测试", "测试开发"),
                    ("部署", "部署运维"),
                    ("配置", "配置管理"),
                    ("监控", "监控告警"),
                ]
            }
        }
    }

    pub fn distill_skill_desc(&self, cmd: &str, count: u32) -> String {
        match self.language {
            Language::En => format!("Auto-distilled skill: command {} used {} times", cmd, count),
            Language::ZhCn => format!("自动蒸馏技能：命令 {} 已使用 {} 次", cmd, count),
            Language::ZhTw => format!("自動蒸餾技能：命令 {} 已使用 {} 次", cmd, count),
        }
    }

    pub fn distill_topic_desc(&self, topic: &str, count: u32) -> String {
        match self.language {
            Language::En => format!("Auto-distilled skill: You frequently perform operations related to 「{}」 ({} times)", topic, count),
            Language::ZhCn => format!("自动蒸馏技能：您经常进行「{}」相关操作（{} 次）", topic, count),
            Language::ZhTw => format!("自動蒸餾技能：您經常進行「{}」相關操作（{} 次）", topic, count),
        }
    }

    // ========================================================================
    // Knowledge — Swagger
    // ========================================================================

    pub fn swagger_available_tools(&self) -> &str {
        match self.language {
            Language::En => "## Available System API Tools\n\n",
            Language::ZhCn => "## 可用的系统 API 工具\n\n",
            Language::ZhTw => "## 可用的系統 API 工具\n\n",
        }
    }

    pub fn swagger_param_required(&self) -> &str {
        match self.language {
            Language::En => " [Required]",
            Language::ZhCn => " [必填]",
            Language::ZhTw => " [必填]",
        }
    }

    pub fn swagger_params_label(&self) -> &str {
        match self.language {
            Language::En => "  Parameters:\n",
            Language::ZhCn => "  参数:\n",
            Language::ZhTw => "  參數:\n",
        }
    }

    // ========================================================================
    // Config — 模型配置
    // ========================================================================

    pub fn config_current_model_title(&self) -> &str {
        match self.language {
            Language::En => "## Current Model Configuration",
            Language::ZhCn => "## 当前模型配置",
            Language::ZhTw => "## 目前模型配置",
        }
    }

    pub fn config_expert_model(&self) -> &str {
        match self.language {
            Language::En => "- Expert model: {}",
            Language::ZhCn => "- Expert 模型: {}",
            Language::ZhTw => "- Expert 模型: {}",
        }
    }

    // ========================================================================
    // Log / Info messages
    // ========================================================================

    pub fn log_chat_processing(&self) -> &str {
        match self.language {
            Language::En => "Chat mode processing message: tenant={}, session={}, content={}",
            Language::ZhCn => "Chat 模式处理消息: 租户={}, 会话={}, 内容={}",
            Language::ZhTw => "Chat 模式處理訊息: 租戶={}, 會話={}, 內容={}",
        }
    }

    pub fn log_expert_processing(&self) -> &str {
        match self.language {
            Language::En => "Expert mode processing message: tenant={}, session={}, content={}",
            Language::ZhCn => "Expert 模式处理消息: 租户={}, 会话={}, 内容={}",
            Language::ZhTw => "Expert 模式處理訊息: 租戶={}, 會話={}, 內容={}",
        }
    }

    pub fn log_chat_response_done(&self) -> &str {
        match self.language {
            Language::En => "Chat mode response completed: tenant={}, session={}, response_length={}",
            Language::ZhCn => "Chat 模式响应完成: 租户={}, 会话={}, 回复长度={}",
            Language::ZhTw => "Chat 模式回應完成: 租戶={}, 會話={}, 回覆長度={}",
        }
    }

    pub fn log_expert_response_done(&self) -> &str {
        match self.language {
            Language::En => "Expert mode response completed: tenant={}, session={}, task_type={}, response_length={}",
            Language::ZhCn => "Expert 模式响应完成: 租户={}, 会话={}, 任务类型={}, 回复长度={}",
            Language::ZhTw => "Expert 模式回應完成: 租戶={}, 會話={}, 任務類型={}, 回覆長度={}",
        }
    }

    pub fn log_llm_call(&self) -> &str {
        match self.language {
            Language::En => "ChatAgent calling LLM: model={}, context_len={}, history_len={}",
            Language::ZhCn => "ChatAgent 调用 LLM: model={}, context_len={}, history_len={}",
            Language::ZhTw => "ChatAgent 呼叫 LLM: model={}, context_len={}, history_len={}",
        }
    }

    pub fn log_llm_success(&self) -> &str {
        match self.language {
            Language::En => "ChatAgent LLM call succeeded: response_length={}",
            Language::ZhCn => "ChatAgent LLM 调用成功: 响应长度={}",
            Language::ZhTw => "ChatAgent LLM 呼叫成功: 回應長度={}",
        }
    }

    pub fn log_llm_fallback(&self) -> &str {
        match self.language {
            Language::En => "ChatAgent LLM call failed, falling back to template engine: {}",
            Language::ZhCn => "ChatAgent LLM 调用失败，降级到模板引擎: {}",
            Language::ZhTw => "ChatAgent LLM 呼叫失敗，降級到模板引擎: {}",
        }
    }

    pub fn log_expert_llm_call(&self) -> &str {
        match self.language {
            Language::En => "ExpertAgent calling LLM: model={}, task_type={}, context_len={}, history_len={}",
            Language::ZhCn => "ExpertAgent 调用 LLM: model={}, task_type={}, context_len={}, history_len={}",
            Language::ZhTw => "ExpertAgent 呼叫 LLM: model={}, task_type={}, context_len={}, history_len={}",
        }
    }

    pub fn log_expert_llm_success(&self) -> &str {
        match self.language {
            Language::En => "ExpertAgent LLM call succeeded: response_length={}",
            Language::ZhCn => "ExpertAgent LLM 调用成功: 响应长度={}",
            Language::ZhTw => "ExpertAgent LLM 呼叫成功: 回應長度={}",
        }
    }

    pub fn log_expert_llm_fallback(&self) -> &str {
        match self.language {
            Language::En => "ExpertAgent LLM call failed, falling back to template engine: {}",
            Language::ZhCn => "ExpertAgent LLM 调用失败，降级到模板引擎: {}",
            Language::ZhTw => "ExpertAgent LLM 呼叫失敗，降級到模板引擎: {}",
        }
    }

    pub fn log_no_swagger_tools(&self) -> &str {
        match self.language {
            Language::En => "No Swagger API tool definitions found",
            Language::ZhCn => "未找到 Swagger API 工具定义",
            Language::ZhTw => "未找到 Swagger API 工具定義",
        }
    }

    pub fn log_swagger_tools_loaded(&self) -> &str {
        match self.language {
            Language::En => "Loaded {} Swagger API tools",
            Language::ZhCn => "已加载 {} 个 Swagger API 工具",
            Language::ZhTw => "已載入 {} 個 Swagger API 工具",
        }
    }

    pub fn log_swagger_context_registered(&self) -> &str {
        match self.language {
            Language::En => "ExpertAgent has injected Swagger API context, length={}",
            Language::ZhCn => "ExpertAgent 已注入 Swagger API 上下文，长度={}",
            Language::ZhTw => "ExpertAgent 已注入 Swagger API 上下文，長度={}",
        }
    }

    pub fn log_ws_connected(&self) -> &str {
        match self.language {
            Language::En => "WebSocket client connected: tenant={}, user={}, mode={:?}",
            Language::ZhCn => "WebSocket 客户端已连接: 租户={}, 用户={}, 模式={:?}",
            Language::ZhTw => "WebSocket 用戶端已連線: 租戶={}, 用戶={}, 模式={:?}",
        }
    }

    pub fn log_ws_disconnected(&self) -> &str {
        match self.language {
            Language::En => "WebSocket client disconnected: tenant={}",
            Language::ZhCn => "WebSocket 客户端断开连接: 租户={}",
            Language::ZhTw => "WebSocket 用戶端斷開連線: 租戶={}",
        }
    }

    pub fn log_distill_start(&self) -> &str {
        match self.language {
            Language::En => "Starting memory distillation: tenant={}",
            Language::ZhCn => "开始记忆蒸馏: 租户={}",
            Language::ZhTw => "開始記憶蒸餾: 租戶={}",
        }
    }

    pub fn log_distill_no_data(&self) -> &str {
        match self.language {
            Language::En => "Tenant {} has no session data, skipping distillation",
            Language::ZhCn => "租户 {} 没有会话数据，跳过蒸馏",
            Language::ZhTw => "租戶 {} 沒有會話資料，跳過蒸餾",
        }
    }

    pub fn log_distill_empty(&self) -> &str {
        match self.language {
            Language::En => "Tenant {} sessions empty, skipping distillation",
            Language::ZhCn => "租户 {} 会话为空，跳过蒸馏",
            Language::ZhTw => "租戶 {} 會話為空，跳過蒸餾",
        }
    }

    pub fn log_distill_analysis_done(&self) -> &str {
        match self.language {
            Language::En => "Distillation analysis completed: tenant={}, total_messages={}, found {} command patterns, {} topic patterns",
            Language::ZhCn => "蒸馏分析完成: 租户={}, 总消息数={}, 发现 {} 个命令模式, {} 个话题模式",
            Language::ZhTw => "蒸餾分析完成: 租戶={}, 總訊息數={}, 發現 {} 個命令模式, {} 個話題模式",
        }
    }

    pub fn log_distill_no_patterns(&self) -> &str {
        match self.language {
            Language::En => "Tenant {} has no distillable skill patterns (messages={}), skipping",
            Language::ZhCn => "租户 {} 未发现可蒸馏的技能模式（消息数={}），跳过",
            Language::ZhTw => "租戶 {} 未發現可蒸餾的技能模式（訊息數={}），跳過",
        }
    }

    pub fn log_distill_complete(&self) -> &str {
        match self.language {
            Language::En => "Memory distillation completed: tenant={}, added {} skills, updated {} skills, total {} skills",
            Language::ZhCn => "记忆蒸馏完成: 租户={}, 新增 {} 个技能, 更新 {} 个技能, 当前共 {} 个技能",
            Language::ZhTw => "記憶蒸餾完成: 租戶={}, 新增 {} 個技能, 更新 {} 個技能, 目前共 {} 個技能",
        }
    }
}

// ========================================================================
// 为 Language 实现 Display
// ========================================================================

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Language::En => write!(f, "en"),
            Language::ZhCn => write!(f, "zh-CN"),
            Language::ZhTw => write!(f, "zh-TW"),
        }
    }
}
