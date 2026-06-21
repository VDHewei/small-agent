//! # HTTP/WebSocket 服务层 (Server Layer)
//!
//! 基于 Axum 框架提供 HTTP REST API 和 WebSocket 实时通信服务。
//!
//! ## API 路由
//! - `POST /api/v1/agent/chat` — HTTP 聊天接口
//! - `GET  /api/v1/agent/ws` — WebSocket 实时聊天
//! - `GET  /api/v1/health` — 健康检查
//! - `GET  /api/v1/agent/skills` — 获取可用技能列表
//! - `GET  /api/v1/knowledge/tree` — 获取知识库文件树
//! - `GET  /api/v1/agent/sessions` — 获取会话列表
//! - `GET  /` — 提供 Web UI 静态页面
//!
//! ## 多端支持
//! - REST API 供 WebUI 和第三方集成
//! - WebSocket 供桌面客户端（Tauri）和 WebUI 实时通信
//! - 静态文件服务供 WebUI 浏览器访问

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    extract::{Query, State, WebSocketUpgrade},
    response::{IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use tracing::{info, warn};

use crate::agent::chat::ChatAgent;
use crate::agent::expert::ExpertAgent;
use crate::agent::{AgentContext, AgentMode, AgentResponse};
use crate::config::AppConfig;
use crate::knowledge::KnowledgeBase;
use crate::memory::tenant::{Message, TenantSessionManager};
use crate::skills::{LocalSkillRegistry, SkillRegistry};
use assets_i8n::I18n;

/// 聊天请求体
#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    /// 用户消息内容
    pub message: String,
    /// 租户 ID（可选，默认 "default"）
    pub tenant_id: Option<String>,
    /// 会话 ID（可选，不提供则创建新会话）
    pub session_id: Option<String>,
    /// 用户 ID（可选，默认 "anonymous"）
    pub user_id: Option<String>,
    /// Agent 模式：chat / expert（可选，默认 chat）
    pub mode: Option<String>,
}

/// 聊天响应体
#[derive(Debug, Serialize)]
pub struct ChatResponse {
    /// 是否成功
    pub success: bool,
    /// Agent 响应内容
    pub data: Option<AgentResponse>,
    /// 错误信息
    pub error: Option<String>,
}

/// 应用共享状态
pub struct AppState {
    /// 系统配置
    pub config: AppConfig,
    /// 租户会话管理器
    pub tenant_manager: Arc<TenantSessionManager>,
    /// Chat 模式 Agent
    pub chat_agent: ChatAgent,
    /// Expert 模式 Agent
    pub expert_agent: ExpertAgent,
    /// 国际化
    pub i18n: I18n,
}

impl AppState {
    /// 创建新的应用状态
    pub async fn new(config: AppConfig) -> anyhow::Result<Self> {
        // 初始化知识库
        let knowledge = KnowledgeBase::load(
            Some(&config.knowledge.system_doc_path),
            Some(&config.knowledge.user_doc_path),
            Some(&config.knowledge.swagger_dir),
        ).unwrap_or_else(|e| {
            warn!("知识库加载失败（部分功能可能不可用）: {}", e);
            KnowledgeBase::new()
        });

        // 初始化本地注册表 & 技能注册表
        let local_registry = LocalSkillRegistry::init_at(&config.skills.local_registry_dir)
            .unwrap_or_else(|e| {
                warn!("本地注册表初始化失败: {}", e);
                LocalSkillRegistry::open_at(&config.skills.local_registry_dir)
            });

        let mut skill_registry = SkillRegistry::load_from_dir(&config.skills.system_skills_dir)
            .unwrap_or_else(|e| {
                warn!("技能加载失败: {}", e);
                SkillRegistry::new()
            });

        // 从本地注册表同步技能
        if let Err(e) = skill_registry.sync_from_local(&local_registry) {
            warn!("本地注册表同步失败: {}", e);
        }

        // 初始化租户管理器
        let tenant_manager = Arc::new(TenantSessionManager::new(
            config.tenant.data_dir.clone(),
        ));

        // 创建 Agent 上下文
        let agent_context = AgentContext::new(
            config.clone(),
            knowledge,
            tenant_manager.clone(),
            skill_registry,
            assets_i8n::global_i18n().clone(),
        );

        // 创建 Chat 和 Expert Agent
        let chat_agent = ChatAgent::new(agent_context.clone_agent_context());
        let expert_agent = ExpertAgent::new(agent_context);

        Ok(Self {
            config,
            tenant_manager,
            chat_agent,
            expert_agent,
            i18n: assets_i8n::global_i18n().clone(),
        })
    }

    /// 处理聊天请求
    pub async fn handle_chat(&self, req: ChatRequest) -> ChatResponse {
        let tenant_id = req.tenant_id.unwrap_or_else(|| "default".to_string());
        let user_id = req.user_id.unwrap_or_else(|| "anonymous".to_string());
        let mode = AgentMode::from_str(req.mode.as_deref().unwrap_or("chat"));

        // 获取或创建会话
        let session_id = match &req.session_id {
            Some(sid) => sid.clone(),
            None => {
                let session = self.tenant_manager.create_session(&tenant_id, &user_id).await;
                session.id
            }
        };

        // 记录用户消息
        if let Err(e) = self.tenant_manager
            .add_message(&tenant_id, &session_id, Message::user(&req.message))
            .await
        {
            warn!("记录消息失败: {}", e);
        }

        // 根据模式选择 Agent
        let response = match mode {
            AgentMode::Chat => {
                self.chat_agent
                    .process_message(&tenant_id, &session_id, &req.message)
                    .await
            }
            AgentMode::Expert => {
                self.expert_agent
                    .process_message(&tenant_id, &session_id, &req.message)
                    .await
            }
        };

        // 记录助手响应
        if let Err(e) = self.tenant_manager
            .add_message(&tenant_id, &session_id, Message::assistant(&response.content))
            .await
        {
            warn!("记录助手响应失败: {}", e);
        }

        ChatResponse {
            success: true,
            data: Some(response),
            error: None,
        }
    }
}

/// 健康检查处理器
async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "service": "small-agent"
    }))
}

/// HTTP 聊天处理器
async fn chat_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ChatRequest>,
) -> Json<ChatResponse> {
    let response = state.handle_chat(req).await;
    Json(response)
}

/// WebSocket 升级处理器
///
/// 接收客户端 WebSocket 连接请求，升级为双向实时通信通道。
/// 客户端发送 JSON 格式的消息，服务端流式返回 Agent 响应。
async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(params): Query<WsQueryParams>,
) -> Response {
    let tenant_id = params.tenant_id.clone().unwrap_or_else(|| "default".to_string());
    let user_id = params.user_id.clone().unwrap_or_else(|| "anonymous".to_string());
    let mode = AgentMode::from_str(params.mode.as_deref().unwrap_or("chat"));

    ws.on_upgrade(move |socket| {
        handle_ws_socket(socket, state, tenant_id, user_id, mode)
    })
}

/// WebSocket 查询参数
#[derive(Debug, Deserialize)]
pub struct WsQueryParams {
    /// 租户 ID（可选，默认 "default"）
    pub tenant_id: Option<String>,
    /// 用户 ID（可选，默认 "anonymous"）
    pub user_id: Option<String>,
    /// Agent 模式：chat / expert（可选，默认 chat）
    pub mode: Option<String>,
}

/// WebSocket 连接处理（双向流式通信）
///
/// 使用 WebSocket 建立持久连接，实现实时双向消息传递：
/// 1. 客户端发送 JSON 消息 `{"message": "..."}`
/// 2. 服务端 Agent 处理后返回 JSON 响应 `{"content": "...", "mode": "..."}`
/// 3. 连接保持长连接，直到客户端主动断开
async fn handle_ws_socket(
    socket: axum::extract::ws::WebSocket,
    state: Arc<AppState>,
    tenant_id: String,
    user_id: String,
    mode: AgentMode,
) {
    info!(
        "WebSocket 客户端已连接: 租户={}, 用户={}, 模式={:?}",
        tenant_id, user_id, mode
    );

    // 创建会话
    let session = state.tenant_manager.create_session(&tenant_id, &user_id).await;
    let session_id = session.id.clone();
    let mut current_mode = mode;

    // 将 WebSocket 拆分为发送端和接收端
    let (mut sender, mut receiver) = socket.split();

    // 发送欢迎消息（可选）
    let welcome = serde_json::json!({
        "type": "connected",
        "session_id": session_id,
        "mode": AgentMode::display_name(&state.i18n, &current_mode),
        "message": state.i18n.ws_welcome()
    });
    let _ = sender.send(axum::extract::ws::Message::Text(
        serde_json::to_string(&welcome).unwrap().into(),
    )).await;

    // 接收消息循环
    while let Some(msg) = receiver.next().await {
        match msg {
            Ok(axum::extract::ws::Message::Text(text)) => {
                // 解析客户端消息
                let message = if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                    parsed.get("message")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| text.to_string())
                } else {
                    text.to_string()
                };

                // 处理系统命令（模式切换等）
                let trimmed = message.trim();
                match trimmed {
                    "/chat" => {
                        current_mode = AgentMode::Chat;
                        let resp = serde_json::json!({
                            "type": "mode_switch",
                            "mode": AgentMode::display_name(&state.i18n, &current_mode),
                            "content": state.i18n.ws_switched_chat()
                        });
                        let _ = sender.send(axum::extract::ws::Message::Text(
                            serde_json::to_string(&resp).unwrap().into(),
                        )).await;
                        continue;
                    }
                    "/expert" => {
                        current_mode = AgentMode::Expert;
                        let resp = serde_json::json!({
                            "type": "mode_switch",
                            "mode": AgentMode::display_name(&state.i18n, &current_mode),
                            "content": state.i18n.ws_switched_expert()
                        });
                        let _ = sender.send(axum::extract::ws::Message::Text(
                            serde_json::to_string(&resp).unwrap().into(),
                        )).await;
                        continue;
                    }
                    "/exit" | "/quit" | "/close" => {
                        let _ = sender.send(axum::extract::ws::Message::Close(None)).await;
                        break;
                    }
                    _ => {}
                }

                // 记录用户消息
                if let Err(e) = state.tenant_manager
                    .add_message(&tenant_id, &session_id, Message::user(&message))
                    .await
                {
                    warn!("WebSocket 记录消息失败: {}", e);
                }

                // 处理消息
                let response = match current_mode {
                    AgentMode::Chat => {
                        state.chat_agent
                            .process_message(&tenant_id, &session_id, &message)
                            .await
                    }
                    AgentMode::Expert => {
                        state.expert_agent
                            .process_message(&tenant_id, &session_id, &message)
                            .await
                    }
                };

                // 记录助手响应
                if let Err(e) = state.tenant_manager
                    .add_message(&tenant_id, &session_id, Message::assistant(&response.content))
                    .await
                {
                    warn!("记录助手响应失败: {}", e);
                }

                // 构建并发送响应
                let ws_response = serde_json::json!({
                    "type": "response",
                    "content": response.content,
                    "mode": match response.mode {
                        AgentMode::Chat => "chat",
                        AgentMode::Expert => "expert",
                    },
                    "has_ui_actions": response.has_ui_actions,
                    "ui_actions": response.ui_actions,
                    "session_id": response.session_id,
                });

                if let Err(e) = sender.send(axum::extract::ws::Message::Text(
                    serde_json::to_string(&ws_response).unwrap().into(),
                )).await {
                    warn!("WebSocket 发送消息失败: {}", e);
                    break;
                }
            }
            Ok(axum::extract::ws::Message::Close(_)) => {
                info!("WebSocket 客户端主动断开连接");
                break;
            }
            Ok(axum::extract::ws::Message::Ping(data)) => {
                // 响应 Ping 保持心跳
                let _ = sender.send(axum::extract::ws::Message::Pong(data)).await;
            }
            Err(e) => {
                warn!("WebSocket 接收错误: {}", e);
                break;
            }
            _ => {} // 忽略其他消息类型（Binary, Pong）
        }
    }

    // 关闭会话
    state.tenant_manager.close_session(&tenant_id, &session_id).await;
    info!("WebSocket 客户端断开连接: 租户={}", tenant_id);
}

/// 会话列表查询参数
#[derive(Debug, Deserialize)]
pub struct SessionQueryParams {
    /// 租户 ID（可选，默认 "default"）
    pub tenant_id: Option<String>,
    /// 用户 ID（可选，默认 "anonymous"）
    pub user_id: Option<String>,
}

/// 技能列表处理器
///
/// 返回当前所有已注册的可用技能列表。
async fn skills_handler(
    State(state): State<Arc<AppState>>,
) -> Json<serde_json::Value> {
    let skills = state.config.skills.system_skills_dir.clone();
    let registry = SkillRegistry::load_from_dir(&skills).unwrap_or_else(|_| SkillRegistry::new());
    let all = registry.all_skills();
    let skills_json: Vec<serde_json::Value> = all.iter().map(|s| {
        serde_json::json!({
            "id": s.id,
            "name": s.name,
            "display_name": s.display_name,
            "description": s.description,
            "is_system": s.is_system,
            "is_favorite": s.is_favorite,
            "triggers": s.triggers,
        })
    }).collect();

    Json(serde_json::json!({
        "success": true,
        "skills": skills_json,
        "total": skills_json.len(),
    }))
}

/// 知识库文件树处理器
///
/// 返回已加载的知识库条目列表，包含文件类型、名称和摘要。
async fn knowledge_tree_handler(
    State(state): State<Arc<AppState>>,
) -> Json<serde_json::Value> {
    let tree: Vec<serde_json::Value> = state.chat_agent.all_knowledge_entries()
        .await
        .iter()
        .map(|entry| {
            serde_json::json!({
                "name": entry.name,
                "doc_type": format!("{:?}", entry.doc_type),
                "source_path": entry.source_path,
                "tags": entry.tags,
                "preview": entry.content.chars().take(100).collect::<String>(),
            })
        })
        .collect();

    Json(serde_json::json!({
        "success": true,
        "entries": tree,
        "total": tree.len(),
    }))
}

/// 会话列表处理器
///
/// 返回指定租户的所有会话摘要列表。
async fn sessions_handler(
    State(state): State<Arc<AppState>>,
    Query(params): Query<SessionQueryParams>,
) -> Json<serde_json::Value> {
    let tenant_id = params.tenant_id.unwrap_or_else(|| "default".to_string());
    let sessions = state.tenant_manager.get_active_sessions(&tenant_id).await;

    let sessions_json: Vec<serde_json::Value> = sessions.iter().map(|s| {
        serde_json::json!({
            "id": s.id,
            "user_id": s.user_id,
            "created_at": s.created_at,
            "updated_at": s.updated_at,
            "active": s.active,
            "summary": s.summary,
            "message_count": s.messages.len(),
            "preview": s.messages.first()
                .filter(|m| m.role == "user")
                .map(|m| m.content.chars().take(50).collect::<String>()),
        })
    }).collect();

    Json(serde_json::json!({
        "success": true,
        "sessions": sessions_json,
        "total": sessions_json.len(),
    }))
}

/// 启动 HTTP 服务
///
/// 提供 REST API、WebSocket 实时通信和 Web UI 静态文件服务。
/// 路由配置：
/// - `GET  /` — Web UI 首页
/// - `GET  /api/v1/health` — 健康检查
/// - `POST /api/v1/agent/chat` — HTTP 聊天接口
/// - `GET  /api/v1/agent/ws` — WebSocket 实时聊天
/// - `GET  /api/v1/agent/skills` — 获取技能列表
/// - `GET  /api/v1/knowledge/tree` — 知识库文件树
/// - `GET  /api/v1/agent/sessions` — 会话列表
pub async fn start_server(config: AppConfig) -> anyhow::Result<()> {
    let i18n = assets_i8n::global_i18n();
    let state = Arc::new(AppState::new(config.clone()).await?);

    // 配置 CORS
    let cors = if config.server.enable_cors {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
    };

    // 构建 API 路由
    let app = Router::new()
        // Web UI 静态文件服务
        .fallback_service(ServeDir::new(&config.web.static_dir))
        // API 路由
        .route("/api/v1/health", get(health_check))
        .route("/api/v1/agent/chat", post(chat_handler))
        .route("/api/v1/agent/ws", get(ws_handler))
        .route("/api/v1/agent/skills", get(skills_handler))
        .route("/api/v1/knowledge/tree", get(knowledge_tree_handler))
        .route("/api/v1/agent/sessions", get(sessions_handler))
        .layer(cors)
        .with_state(state);

    // 启动监听
    let addr: SocketAddr = config
        .server
        .listen_addr
        .parse()
        .map_err(|e| anyhow::anyhow!("无效的监听地址: {}", e))?;

    info!("{}", i18n.server_starting_fmt(&addr.to_string()));
    println!("{}", i18n.server_started_fmt(&addr.to_string()));
    if config.web.enabled {
        info!("Web UI 静态服务已启用: 目录={}", config.web.static_dir.display());
        println!("  Web UI: http://{}/", addr);
    }

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

// ================================================================
// 单元测试
// ================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::memory::tenant::TenantSessionManager;
    use assets_i8n::{I18n, Language};
    use std::path::PathBuf;
    use std::sync::Arc;
    use tower::ServiceExt; // for Router::oneshot

    /// 创建测试用的 AppState
    async fn create_test_state() -> Arc<AppState> {
        let config = AppConfig::default();
        let knowledge = KnowledgeBase::new();
        let skill_registry = SkillRegistry::new();
        let tenant_manager = Arc::new(TenantSessionManager::new(PathBuf::from("/tmp/test-server")));
        let agent_context = AgentContext::new(
            config.clone(),
            knowledge,
            tenant_manager.clone(),
            skill_registry,
            I18n::new(Language::ZhCn),
        );
        let chat_agent = ChatAgent::new(agent_context.clone_agent_context());
        let expert_agent = ExpertAgent::new(agent_context);

        Arc::new(AppState {
            config,
            tenant_manager,
            chat_agent,
            expert_agent,
            i18n: I18n::new(Language::ZhCn),
        })
    }

    /// 创建测试用的路由（不绑定端口，用于 oneshot 测试）
    fn create_test_router(state: Arc<AppState>) -> Router {
        Router::new()
            .route("/api/v1/health", get(health_check))
            .route("/api/v1/agent/chat", post(chat_handler))
            .route("/api/v1/agent/skills", get(skills_handler))
            .route("/api/v1/knowledge/tree", get(knowledge_tree_handler))
            .route("/api/v1/agent/sessions", get(sessions_handler))
            .with_state(state)
    }

    // ----------------------------------------------------------------
    // 健康检查测试
    // ----------------------------------------------------------------

    #[tokio::test]
    async fn test_health_check_returns_ok() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/health")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), 200);

        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["status"], "ok");
        assert_eq!(json["service"], "small-agent");
        assert!(json["version"].is_string());
    }

    // ----------------------------------------------------------------
    // HTTP Chat 接口测试
    // ----------------------------------------------------------------

    #[tokio::test]
    async fn test_chat_handler_with_valid_request() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        let req_body = serde_json::json!({
            "message": "你好",
            "tenant_id": "test_tenant",
            "user_id": "test_user",
            "mode": "chat",
        });

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/agent/chat")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(serde_json::to_string(&req_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), 200);

        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true);
        assert!(json["data"].is_object());
        assert!(json["data"]["content"].is_string());
        assert!(json["data"]["session_id"].is_string());
    }

    #[tokio::test]
    async fn test_chat_handler_default_values() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        // 不提供可选字段，测试默认值
        let req_body = serde_json::json!({
            "message": "你好",
        });

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/agent/chat")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(serde_json::to_string(&req_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), 200);
        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true);
    }

    #[tokio::test]
    async fn test_chat_handler_expert_mode() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        let req_body = serde_json::json!({
            "message": "编写一个 SQL 查询",
            "mode": "expert",
        });

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/agent/chat")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(serde_json::to_string(&req_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), 200);
        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true);
    }

    #[tokio::test]
    async fn test_chat_handler_invalid_body() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        // 发送无效的 JSON
        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/agent/chat")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from("invalid json"))
                    .unwrap(),
            )
            .await
            .unwrap();

        // Axum 应返回 400 Bad Request 或 422 Unprocessable Entity
        assert!(response.status().is_client_error());
    }

    // ----------------------------------------------------------------
    // 技能列表 API 测试
    // ----------------------------------------------------------------

    #[tokio::test]
    async fn test_skills_handler_returns_list() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/agent/skills")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), 200);

        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true);
        assert!(json["skills"].is_array());
        assert!(json["total"].is_number());
    }

    // ----------------------------------------------------------------
    // 知识库文件树 API 测试
    // ----------------------------------------------------------------

    #[tokio::test]
    async fn test_knowledge_tree_handler() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/knowledge/tree")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), 200);

        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true);
        assert!(json["entries"].is_array());
    }

    // ----------------------------------------------------------------
    // 会话列表 API 测试
    // ----------------------------------------------------------------

    #[tokio::test]
    async fn test_sessions_handler() {
        let state = create_test_state().await;
        let app = create_test_router(state);

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/agent/sessions?tenant_id=test_tenant")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), 200);

        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true);
        assert!(json["sessions"].is_array());
    }

    // ----------------------------------------------------------------
    // WebSocket 查询参数解析测试
    // ----------------------------------------------------------------

    #[test]
    fn test_ws_query_params_default() {
        let params = WsQueryParams {
            tenant_id: None,
            user_id: None,
            mode: None,
        };
        assert_eq!(params.tenant_id, None);
        assert_eq!(params.user_id, None);
        assert_eq!(params.mode, None);
    }

    #[test]
    fn test_chat_request_deserialization() {
        let json = r#"{"message":"hello","tenant_id":"t1","session_id":"s1","user_id":"u1","mode":"expert"}"#;
        let req: ChatRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.message, "hello");
        assert_eq!(req.tenant_id, Some("t1".to_string()));
        assert_eq!(req.session_id, Some("s1".to_string()));
        assert_eq!(req.user_id, Some("u1".to_string()));
        assert_eq!(req.mode, Some("expert".to_string()));
    }

    #[test]
    fn test_chat_response_serialization() {
        let resp = ChatResponse {
            success: true,
            data: Some(AgentResponse {
                content: "测试回复".to_string(),
                mode: AgentMode::Chat,
                has_ui_actions: false,
                ui_actions: vec![],
                session_id: Some("test-session".to_string()),
            }),
            error: None,
        };
        let json = serde_json::to_string(&resp).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["success"], true);
        assert_eq!(parsed["data"]["content"], "测试回复");
        assert_eq!(parsed["data"]["mode"], "Chat");
    }

    // ----------------------------------------------------------------
    // AppState 创建测试
    // ----------------------------------------------------------------

    #[tokio::test]
    async fn test_app_state_creation() {
        let config = AppConfig::default();
        let state = AppState::new(config).await;
        assert!(state.is_ok());
    }

    // ----------------------------------------------------------------
    // ChatRequest 边界测试
    // ----------------------------------------------------------------

    #[test]
    fn test_chat_request_minimal() {
        // 只有必填字段
        let json = r#"{"message":"test"}"#;
        let req: ChatRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.message, "test");
        assert!(req.tenant_id.is_none());
        assert!(req.session_id.is_none());
        assert!(req.user_id.is_none());
        assert!(req.mode.is_none());
    }

    #[test]
    fn test_chat_request_empty_message() {
        let json = r#"{"message":""}"#;
        let req: ChatRequest = serde_json::from_str(json).unwrap();
        assert!(req.message.is_empty());
    }
}
