//! WebSocket support for real-time forum updates

use crate::infrastructure::auth::AuthService;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Extension, Query, TypedHeader,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use axum_extra::headers::{authorization::Bearer, Authorization};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, Mutex};
use tracing::{debug, info, warn};
use uuid::Uuid;

// ===== Message Types =====

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ClientMessage {
    // Subscribe to a thread for real-time updates
    SubscribeThread { thread_id: Uuid },
    // Unsubscribe from a thread
    UnsubscribeThread { thread_id: Uuid },
    // Subscribe to user's notifications
    SubscribeNotifications,
    // Heartbeat/ping
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ServerMessage {
    // New reaction on a post
    PostReactionAdded {
        post_id: Uuid,
        reaction_type: String,
        counts: serde_json::Value,
        user_reaction: Option<String>,
    },
    // New reaction on a thread
    ThreadReactionAdded {
        thread_id: Uuid,
        reaction_type: String,
        counts: serde_json::Value,
        user_reaction: Option<String>,
    },
    // New post in a thread
    NewPost {
        thread_id: Uuid,
        post: crate::domain::models::PostWithAuthor,
    },
    // New notification for the user
    Notification {
        notification: crate::domain::models::NotificationResponse,
    },
    // Notification summary update
    NotificationSummary {
        unread_count: i64,
    },
    // Thread watch status changed
    ThreadWatchStatus {
        thread_id: Uuid,
        is_watching: bool,
    },
    // User watch status changed
    UserWatchStatus {
        user_id: Uuid,
        is_watching: bool,
    },
    // User online/offline status
    UserOnline {
        user_id: Uuid,
        is_online: bool,
    },
    // Pong response
    Pong,
    // Error message
    Error { message: String },
    // Subscription confirmed
    Subscribed { channel: String },
    // Unsubscribed confirmed
    Unsubscribed { channel: String },
}

// ===== Connection Manager =====

/// Manages WebSocket connections and broadcasting
#[derive(Clone)]
pub struct WsConnectionManager {
    /// Per-user notification channels
    user_channels: Arc<Mutex<HashMap<Uuid, broadcast::Sender<ServerMessage>>>>,
    /// Thread subscription channels
    thread_channels: Arc<Mutex<HashMap<Uuid, broadcast::Sender<ServerMessage>>>>,
    /// Set of currently online user IDs
    online_users: Arc<Mutex<HashSet<Uuid>>>,
}

impl WsConnectionManager {
    pub fn new() -> Self {
        Self {
            user_channels: Arc::new(Mutex::new(HashMap::new())),
            thread_channels: Arc::new(Mutex::new(HashMap::new())),
            online_users: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// Get or create a user's notification channel
    pub async fn get_user_channel(&self, user_id: Uuid) -> broadcast::Sender<ServerMessage> {
        let mut channels = self.user_channels.lock().await;
        channels
            .entry(user_id)
            .or_insert_with(|| broadcast::channel(100).0)
            .clone()
    }

    /// Get or create a thread's channel
    pub async fn get_thread_channel(&self, thread_id: Uuid) -> broadcast::Sender<ServerMessage> {
        let mut channels = self.thread_channels.lock().await;
        channels
            .entry(thread_id)
            .or_insert_with(|| broadcast::channel(100).0)
            .clone()
    }



    /// Mark user as online and broadcast to all connections
    pub async fn mark_user_online(&self, user_id: Uuid) {
        let mut online = self.online_users.lock().await;
        online.insert(user_id);

        let mut message = ServerMessage::UserOnline {
            user_id,
            is_online: true,
        };

        // Broadcast to all connections (including the user themselves)
        let mut broadcast_online = self.online_users.lock().await;
        for uid in &*online {
            if let Some(sender) = self.user_channels.lock().await.get(uid) {
                let _ = sender.send(ServerMessage::UserOnline {
                    user_id,
                    is_online: true,
                }).await;
            }
        }

        // Also notify via their personal channel
        if let Some(sender) = self.user_channels.lock().await.get(&user_id) {
            let _ = sender.send(message.clone()).await;
        }
    }

    /// Mark user as offline and broadcast to all connections
    pub async fn mark_user_offline(&self, user_id: Uuid) {
        let mut online = self.online_users.lock().await;
        online.remove(&user_id);

        let message = ServerMessage::UserOnline {
            user_id,
            is_online: false,
        };

        // Broadcast offline status to all connections
        let mut broadcast_offline = self.online_users.lock().await;
        for uid in &*online {
            if let Some(sender) = self.user_channels.lock().await.get(uid) {
                let _ = sender.send(message.clone()).await;
            }
        }
    }

    /// Get current online users count
    pub async fn get_online_count(&self) -> usize {
        self.online_users.lock().await.len()
    }

    /// Broadcast to a specific user
    pub async fn send_to_user(&self, user_id: Uuid, msg: ServerMessage) {
        let channels = self.user_channels.lock().await;
        if let Some(sender) = channels.get(&user_id) {
            let _ = sender.send(msg);
        }
    }

    /// Broadcast to all users subscribed to a thread
    pub async fn send_to_thread(&self, thread_id: Uuid, msg: ServerMessage) {
        let channels = self.thread_channels.lock().await;
        if let Some(sender) = channels.get(&thread_id) {
            let _ = sender.send(msg);
        }
    }

    /// Broadcast to all users (for global notifications)
    pub async fn broadcast(&self, msg: ServerMessage) {
        let channels = self.user_channels.lock().await;
        for sender in channels.values() {
            let _ = sender.send(msg.clone());
        }
    }
}

/// WebSocket connection state per connection
struct WsConnection {
    user_id: Uuid,
    subscribed_threads: Vec<Uuid>,
    subscribed_notifications: bool,
    tx: mpsc::UnboundedSender<ServerMessage>,
    rx: Mutex<broadcast::Receiver<ServerMessage>>,
    thread_rx: Mutex<HashMap<Uuid, broadcast::Receiver<ServerMessage>>>,
}

impl WsConnection {
    async fn new(
        user_id: Uuid,
        manager: Arc<WsConnectionManager>,
    ) -> (Self, mpsc::UnboundedReceiver<ServerMessage>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let user_channel = manager.get_user_channel(user_id).await;
        let rx = Mutex::new(user_channel.subscribe());

        let conn = Self {
            user_id,
            subscribed_threads: Vec::new(),
            subscribed_notifications: false,
            tx,
            rx,
            thread_rx: Mutex::new(HashMap::new()),
        };
        (conn, rx)
    }

    fn send(&self, msg: ServerMessage) -> Result<(), mpsc::SendError<ServerMessage>> {
        self.tx.send(msg)
    }
}

/// Query parameters for WebSocket upgrade
#[derive(Debug, Deserialize)]
struct WsQuery {
    token: Option<String>,
}

/// WebSocket upgrade handler
async fn ws_handler(
    ws: WebSocketUpgrade,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(manager): Extension<Arc<WsConnectionManager>>,
    auth: Option<TypedHeader<Authorization<Bearer>>>,
    Query(query): Query<WsQuery>,
) -> impl IntoResponse {
    // El token puede venir en el header Authorization o en ?token=. Los navegadores
    // NO pueden mandar headers custom al abrir un WebSocket, asi que el header debe
    // ser opcional: si no esta, se usa el token del query param (como hace el front).
    let token = auth
        .map(|TypedHeader(a)| a.token().to_string())
        .or(query.token);

    let token = match token {
        Some(t) => t,
        None => {
            warn!("WebSocket connection attempt without token");
            return ws.on_failed_upgrade(|_| {});
        }
    };

    // Validate token
    let claims = match auth_service.validate_token(&token) {
        Ok(c) => c,
        Err(e) => {
            warn!("Invalid WebSocket token: {}", e);
            return ws.on_failed_upgrade(|_| {});
        }
    };

    let user_id = claims.sub;

    info!("WebSocket connection established for user {}", user_id);

    ws.on_upgrade(move |socket| handle_ws_connection(socket, user_id, manager))
}

/// Handle individual WebSocket connection
async fn handle_ws_connection(socket: WebSocket, user_id: Uuid, manager: Arc<WsConnectionManager>) {
    // Mark user as online when connecting
    manager.mark_user_online(user_id).await;

    let (conn, mut outbound_rx) = WsConnection::new(user_id, manager.clone()).await;
    let conn = Arc::new(conn);

    // Split socket into sender and receiver
    let (mut sender, mut receiver) = socket.split();

    // Task: Send messages to client
    let conn_clone = conn.clone();
    let send_task = tokio::spawn(async move {
        while let Some(msg) = outbound_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&msg) {
                if sender.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Task: Receive messages from broadcast channels
    let conn_recv = conn.clone();
    let recv_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                // User notification channel
                msg = conn_recv.rx.lock().await.recv() => {
                    match msg {
                        Ok(msg) => {
                            if let Ok(json) = serde_json::to_string(&msg) {
                                if conn_recv.tx.send(msg).is_err() {
                                    break;
                                }
                            }
                        }
                        Err(_) => break, // Channel closed
                    }
                }
                // Thread channels
                _ = async {
                    let mut rx_map = conn_recv.thread_rx.lock().await;
                    let mut to_remove = Vec::new();
                    for (thread_id, rx) in rx_map.iter_mut() {
                        if let Ok(msg) = rx.recv().await {
                            if conn_recv.tx.send(msg).is_err() {
                                to_remove.push(*thread_id);
                            }
                        } else {
                            to_remove.push(*thread_id);
                        }
                    }
                    for id in to_remove {
                        rx_map.remove(&id);
                    }
                } => {}
            }
        }
    });

    // Task: Handle incoming client messages
    let manager_clone = manager.clone();
    let conn_clone = conn.clone();
    let client_task = tokio::spawn(async move {
        while let Some(msg) = receiver.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Ok(client_msg) = serde_json::from_str::<ClientMessage>(&text) {
                        handle_client_message(client_msg, &conn_clone, &manager_clone).await;
                    }
                }
                Ok(Message::Close(_)) => break,
                Err(_) => break,
                _ => {}
            }
        }
    });

    // Wait for any task to finish (connection closed)
    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
        _ = client_task => {},
    }

    info!("WebSocket connection closed for user {}", user_id);

    // Mark user as offline when disconnecting
    manager.mark_user_offline(user_id).await;
}

/// Handle incoming client messages
async fn handle_client_message(
    msg: ClientMessage,
    conn: &Arc<WsConnection>,
    manager: &Arc<WsConnectionManager>,
) {
    match msg {
        ClientMessage::SubscribeThread { thread_id } => {
            if conn.subscribed_threads.contains(&thread_id) {
                let _ = conn.send(ServerMessage::Subscribed {
                    channel: format!("thread:{}", thread_id),
                });
                return;
            }

            let channel = manager.get_thread_channel(thread_id).await;
            let rx = channel.subscribe();
            conn.thread_rx.lock().await.insert(thread_id, rx);
            conn.subscribed_threads.push(thread_id);

            let _ = conn.send(ServerMessage::Subscribed {
                channel: format!("thread:{}", thread_id),
            });

            debug!("User {} subscribed to thread {}", conn.user_id, thread_id);
        }
        ClientMessage::UnsubscribeThread { thread_id } => {
            conn.subscribed_threads.retain(|id| id != &thread_id);
            conn.thread_rx.lock().await.remove(&thread_id);

            let _ = conn.send(ServerMessage::Unsubscribed {
                channel: format!("thread:{}", thread_id),
            });

            debug!("User {} unsubscribed from thread {}", conn.user_id, thread_id);
        }
        ClientMessage::SubscribeNotifications => {
            if conn.subscribed_notifications {
                let _ = conn.send(ServerMessage::Subscribed {
                    channel: "notifications".to_string(),
                });
                return;
            }
            conn.subscribed_notifications = true;
            let _ = conn.send(ServerMessage::Subscribed {
                channel: "notifications".to_string(),
            });
        }
        ClientMessage::Ping => {
            let _ = conn.send(ServerMessage::Pong);
        }
    }
}

/// Create WebSocket routes
pub fn create_ws_routes() -> Router {
    Router::new().route("/ws", get(ws_handler))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_message_serialization() {
        let msg = ServerMessage::Pong;
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"{"type":"Pong"}"#);
    }

    #[test]
    fn test_client_message_deserialization() {
        let json = r#"{"type":"SubscribeThread","data":{"thread_id":"550e8400-e29b-41d4-a716-446655440000"}}"#;
        let msg: ClientMessage = serde_json::from_str(json).unwrap();
        match msg {
            ClientMessage::SubscribeThread { thread_id } => {
                assert_eq!(thread_id.to_string(), "550e8400-e29b-41d4-a716-446655440000");
            }
            _ => panic!("Wrong message type"),
        }
    }
}
