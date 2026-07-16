use serde::{Deserialize, Serialize};

pub const DEFAULT_SERVER_URL: &str = "http://localhost:2070";

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    pub username: String,
    pub role: String,
    pub is_verified: bool,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct AuthData {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub user: AuthUser,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct AuthApiResponse {
    pub success: bool,
    pub data: Option<AuthData>,
    pub message: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LoginPayload {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WsEvent {
    Connected,
    Message(String),
    Disconnected,
    Error(String),
}

/// Helper to convert HTTP/HTTPS server URL to WS/WSS URL
pub fn get_ws_url(server_url: &str) -> String {
    let trimmed = server_url.trim_end_matches('/');
    if trimmed.starts_with("https://") {
        trimmed.replacen("https://", "wss://", 1)
    } else if trimmed.starts_with("http://") {
        trimmed.replacen("http://", "ws://", 1)
    } else {
        format!("wss://{}", trimmed)
    }
}

/// Performs a login request to the server
pub async fn login(server_url: &str, payload: LoginPayload) -> Result<AuthApiResponse, String> {
    let client = reqwest::Client::new();
    let login_url = format!("{}/login", server_url.trim_end_matches('/'));

    let response = client
        .post(&login_url)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Network error: {}", e))?;

    let status = response.status();
    if !status.is_success() {
        #[derive(Deserialize)]
        struct ErrorResponse {
            message: Option<String>,
        }
        let err_body: Result<ErrorResponse, _> = response.json().await;
        let msg = match err_body {
            Ok(eb) => eb
                .message
                .unwrap_or_else(|| format!("Status code: {}", status)),
            Err(_) => format!("Status code: {}", status),
        };
        return Err(msg);
    }

    let api_response = response
        .json::<AuthApiResponse>()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    if !api_response.success {
        return Err(api_response
            .message
            .unwrap_or_else(|| "Unknown login failure".to_string()));
    }

    Ok(api_response)
}

#[cfg(target_arch = "wasm32")]
pub async fn connect_websocket(
    url: &str,
    event_tx: futures::channel::mpsc::UnboundedSender<WsEvent>,
) -> Result<futures::channel::mpsc::UnboundedSender<String>, String> {
    use futures::{SinkExt, StreamExt};
    use gloo_net::websocket::futures::WebSocket;
    use wasm_bindgen_futures::spawn_local;

    let ws = WebSocket::open(url).map_err(|e| e.to_string())?;

    // Send connected event
    let _ = event_tx.unbounded_send(WsEvent::Connected);

    let (mut write, mut read) = ws.split();
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<String>();

    // Spawn read loop
    let event_tx_clone = event_tx.clone();
    spawn_local(async move {
        while let Some(msg) = read.next().await {
            match msg {
                Ok(gloo_net::websocket::Message::Text(text)) => {
                    if event_tx_clone
                        .unbounded_send(WsEvent::Message(text))
                        .is_err()
                    {
                        break;
                    }
                }
                Err(e) => {
                    let _ = event_tx_clone
                        .unbounded_send(WsEvent::Error(format!("Connection error: {:?}", e)));
                    break;
                }
                _ => {}
            }
        }
        let _ = event_tx_clone.unbounded_send(WsEvent::Disconnected);
    });

    // Spawn write loop
    spawn_local(async move {
        while let Some(msg) = rx.next().await {
            let _ = write.send(gloo_net::websocket::Message::Text(msg)).await;
        }
    });

    Ok(tx)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn connect_websocket(
    url: &str,
    event_tx: futures::channel::mpsc::UnboundedSender<WsEvent>,
) -> Result<futures::channel::mpsc::UnboundedSender<String>, String> {
    use futures::{SinkExt, StreamExt};
    use tokio_tungstenite::connect_async;
    use tokio_tungstenite::tungstenite::protocol::Message;

    // Connect to WebSocket using tokio-tungstenite
    let (ws_stream, _) = connect_async(url).await.map_err(|e| e.to_string())?;

    // Send connected event
    let _ = event_tx.unbounded_send(WsEvent::Connected);

    let (mut write, mut read) = ws_stream.split();
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<String>();

    // Spawn read loop
    let event_tx_clone = event_tx.clone();
    tokio::spawn(async move {
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if event_tx_clone
                        .unbounded_send(WsEvent::Message(text))
                        .is_err()
                    {
                        break;
                    }
                }
                Err(e) => {
                    let _ = event_tx_clone
                        .unbounded_send(WsEvent::Error(format!("Connection error: {:?}", e)));
                    break;
                }
                _ => {}
            }
        }
        let _ = event_tx_clone.unbounded_send(WsEvent::Disconnected);
    });

    // Spawn write loop
    tokio::spawn(async move {
        while let Some(msg) = rx.next().await {
            let _ = write.send(Message::Text(msg)).await;
        }
    });

    Ok(tx)
}
