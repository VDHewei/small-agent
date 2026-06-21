//! # Small Agent — 智能系统集成 AI Agent
//!
//! 统一入口：支持 CLI 聊天模式和 HTTP/WebSocket 服务模式。
//!
//! ## 使用方式
//!
//! ```bash
//! # 终端 CLI 交互模式
//! cargo run -- chat
//!
//! # 启动 HTTP/WS 服务
//! cargo run -- serve
//!
//! # 指定服务监听地址
//! cargo run -- serve --listen 0.0.0.0:8080
//!
//! # 查看帮助
//! cargo run -- --help
//! ```

mod agent;
mod config;
mod knowledge;
mod llm;
mod memory;
mod sandbox;
mod server;
mod skills;

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;
use assets_i8n::{I18n, Language};

/// System Agent — 智能系统集成 AI Agent
///
/// 支持多租户、多语言沙箱、Chat/Expert 双模式。
/// 提供 CLI 终端交互和 HTTP/WebSocket 服务两种运行方式。
#[derive(Parser)]
#[command(
    name = "small-agent",
    version = "0.1.0",
    about = "智能系统集成 AI Agent",
    long_about = "System Agent — 基于 Rust 的高性能、低延迟、多租户 AI Agent 系统。\
                   \n支持 CLI 终端交互和 HTTP/WebSocket 服务两种模式。\
                   \n集成系统文档、Swagger 接口、沙箱脚本扩展和多端 UI 交互。"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// 开启本地终端 CLI/TUI 实时交互模式
    ///
    /// 启动后进入交互式对话界面，支持：
    /// - /chat 切换到 Chat 模式（默认）
    /// - /expert 切换到 Expert 模式
    /// - /help 显示帮助
    /// - /exit 退出
    Chat,
    /// 启动 HTTP/WebSocket 网关服务
    ///
    /// 提供 REST API 和 WebSocket 实时通信，供 WebUI 和桌面客户端连接。
    Serve {
        /// 服务监听地址，格式: IP:PORT
        #[arg(long, default_value = "127.0.0.1:8080")]
        listen: String,
        /// 配置文件路径（可选）
        #[arg(long)]
        config: Option<String>,
    },
    /// 初始化系统（创建默认配置和数据目录）
    Init,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 初始化日志系统
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(true)
        .init();

    let cli = Cli::parse();

    // 加载配置
    let config = match &cli.command {
        Some(Commands::Serve { config: Some(path), .. }) => {
            config::AppConfig::from_file(path)?
        }
        _ => config::AppConfig::load()?,
    };

    match cli.command {
        Some(Commands::Chat) => {
            run_chat_mode(config).await?;
        }
        Some(Commands::Serve { listen, .. }) => {
            // 用命令行参数覆盖配置中的监听地址
            let mut server_config = config.server.clone();
            server_config.listen_addr = listen;
            let mut config = config;
            config.server = server_config;

            server::start_server(config).await?;
        }
        Some(Commands::Init) => {
            run_init().await?;
        }
        None => {
            // 无子命令时显示帮助
            println!("{}", assets_i8n::global_i18n().cli_usage_hint());
        }
    }

    Ok(())
}

/// CLI 聊天模式入口
///
/// 启动一个简易的交互式对话界面，支持 Chat/Expert 模式切换。
async fn run_chat_mode(config: config::AppConfig) -> anyhow::Result<()> {
    let i18n = I18n::new(Language::ZhCn);
    println!("{}", i18n.cli_welcome());
    println!("{}", i18n.cli_help_hint());
    println!();

    // 初始化核心组件
    let knowledge = knowledge::KnowledgeBase::load(
        Some(&config.knowledge.system_doc_path),
        Some(&config.knowledge.user_doc_path),
        Some(&config.knowledge.swagger_dir),
    ).unwrap_or_else(|e| {
        eprintln!("⚠️  知识库加载警告: {}", e);
        knowledge::KnowledgeBase::new()
    });

    // 创建本地技能注册表目录 (.skill_registry)
    let local_registry = skills::LocalSkillRegistry::init_at(&config.skills.local_registry_dir)
        .unwrap_or_else(|e| {
            eprintln!("⚠️  本地注册表初始化警告: {}", e);
            skills::LocalSkillRegistry::open_at(&config.skills.local_registry_dir)
        });

    let skill_registry = skills::SkillRegistry::load_from_dir(&config.skills.system_skills_dir)
        .unwrap_or_else(|e| {
            eprintln!("⚠️  技能加载警告: {}", e);
            skills::SkillRegistry::new()
        });

    // 从本地注册表同步技能到运行时
    let mut skill_registry = skill_registry;
    if let Err(e) = skill_registry.sync_from_local(&local_registry) {
        eprintln!("⚠️  本地注册表同步警告: {}", e);
    }

    let tenant_manager = std::sync::Arc::new(
        memory::TenantSessionManager::new(config.tenant.data_dir.clone())
    );

    let agent_context = agent::AgentContext::new(
        config,
        knowledge,
        tenant_manager.clone(),
        skill_registry,
        i18n.clone(),
    );

    let chat_agent = agent::chat::ChatAgent::new(agent_context.clone_agent_context());
    let expert_agent = agent::expert::ExpertAgent::new(agent_context);
    let tenant_id = "cli_user";
    let user_id = "terminal";
    let session = tenant_manager.create_session(tenant_id, user_id).await;
    let mut current_mode = agent::AgentMode::Chat;

    // 交互循环
    loop {
        print!("[{}] > ", agent::AgentMode::display_name(&i18n, &current_mode));
        use std::io::Write;
        std::io::stdout().flush()?;

        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        let input = input.trim();

        if input.is_empty() {
            continue;
        }

        // 处理系统命令
        match input {
            "/exit" | "/quit" => {
                println!("{}", i18n.goodbye());
                break;
            }
            "/help" => {
                println!("{}", i18n.cli_available_commands());
                println!("{}", i18n.cli_help_commands());
                continue;
            }
            "/chat" => {
                current_mode = agent::AgentMode::Chat;
                println!("{}", i18n.switched_to_chat());
                continue;
            }
            "/expert" => {
                current_mode = agent::AgentMode::Expert;
                println!("{}", i18n.switched_to_expert());
                continue;
            }
            _ => {}
        }

        // 处理用户消息
        let response = match current_mode {
            agent::AgentMode::Chat => {
                chat_agent
                    .process_message(tenant_id, &session.id, input)
                    .await
            }
            agent::AgentMode::Expert => {
                expert_agent
                    .process_message(tenant_id, &session.id, input)
                    .await
            }
        };

        println!();
        println!("{}", response.content);
        println!();

        // 显示 UI 动作（CLI 模式下仅提示）
        if response.has_ui_actions {
            println!("{}", i18n.ui_action_detected_fmt(response.ui_actions.len()));
        }
    }

    Ok(())
}

/// 初始化系统
///
/// 创建默认配置和数据目录结构。
async fn run_init() -> anyhow::Result<()> {
    let i18n = I18n::new(Language::ZhCn);
    println!("{}", i18n.init_start());

    // 创建必要的目录
    let dirs = [
        "data/tenants",
        "docs/swagger",
        "skills/system",
        "skills/user",
        "scripts",
    ];

    for dir in &dirs {
        let path = PathBuf::from(dir);
        if !path.exists() {
            std::fs::create_dir_all(&path)?;
            println!("{}", i18n.init_creating_dir_fmt(dir));
        } else {
            println!("{}", i18n.init_dir_exists_fmt(dir));
        }
    }

    // 创建本地技能注册表目录结构
    let local_registry_dir = ".skill_registry";
    let local_registry_path = PathBuf::from(local_registry_dir);
    if !local_registry_path.exists() {
        std::fs::create_dir_all(&local_registry_path)?;
        println!("{}", i18n.init_creating_dir_fmt(local_registry_dir));
    } else {
        println!("{}", i18n.init_dir_exists_fmt(local_registry_dir));
    }

    // 初始化本地注册表（创建子目录 + 示例技能）
    let local_registry = skills::LocalSkillRegistry::init_at(local_registry_dir)?;
    // 仅在 skills/ 子目录为空时写入默认示例
    let has_skills = std::fs::read_dir(local_registry.skills_dir())
        .map(|mut it| it.next().is_some())
        .unwrap_or(false);
    if !has_skills {
        local_registry.init_default_structure()?;
        println!("  -> 本地注册表示例技能已创建 (.skill_registry/skills/local_hello.json)");
        println!("  -> 示例脚本已创建 (.skill_registry/scripts/hello.lua)");
    }

    // 创建默认配置文件
    let config_path = PathBuf::from("config.yaml");
    if !config_path.exists() {
        let default_config = config::AppConfig::default();
        let yaml = serde_yaml::to_string(&default_config)?;
        std::fs::write(&config_path, yaml)?;
        println!("{}", i18n.init_creating_config_fmt("config.yaml"));
    }

    // 创建示例技能文件
    let example_skill_path = PathBuf::from("skills/system/hello.json");
    if !example_skill_path.exists() {
        let example_skill = serde_json::json!({
            "id": "hello",
            "name": "/hello",
            "display_name": i18n.skill_greeting_name(),
            "description": i18n.skill_greeting_desc(),
            "version": "1.0.0",
            "author": "system",
            "script": null,
            "script_lang": null,
            "triggers": ["hello", "你好", "问候"],
            "is_system": true,
            "is_favorite": false,
            "dependencies": []
        });
        std::fs::write(
            &example_skill_path,
            serde_json::to_string_pretty(&example_skill)?,
        )?;
        println!("{}", i18n.init_creating_skill_fmt("skills/system/hello.json"));
    }

    println!();
    println!("{}", i18n.init_done());
    Ok(())
}
