use dioxus::prelude::*;
use futures::channel::mpsc::UnboundedSender;
use std::collections::HashMap;

mod api;
mod components;

use api::{connect_websocket, get_ws_url, AuthData, DEFAULT_SERVER_URL};
use components::{ChatView, LoginView};

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/main.css");

#[derive(Clone, PartialEq)]
pub enum WsStatus {
    Disconnected,
    Connecting,
    Connected,
    Error(String),
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    // Read the compile-time BACKEND_URL variable, or fallback to default
    let server_url = use_signal(|| {
        option_env!("BACKEND_URL")
            .unwrap_or(DEFAULT_SERVER_URL)
            .to_string()
    });

    // Dark/Light Theme State
    let is_dark = use_signal(|| true);

    // Authentication State
    let mut auth_data = use_signal(|| None::<AuthData>);

    // Chat room state - default to General only
    let rooms = use_signal(|| vec!["general".to_string()]);
    let current_room = use_signal(|| "general".to_string());
    let mut messages = use_signal(Vec::<String>::new);
    let mut ws_sender = use_signal(|| None::<UnboundedSender<String>>);
    let mut connection_status = use_signal(|| WsStatus::Disconnected);

    // Global Online Users Map (username -> room_id)
    let mut global_online_users = use_signal(HashMap::<String, String>::new);

    // Load rooms from localStorage on mount (WASM only)
    use_effect(move || {
        #[cfg(target_arch = "wasm32")]
        {
            let mut rooms = rooms;
            if let Some(window) = web_sys::window() {
                if let Ok(Some(local_storage)) = window.local_storage() {
                    if let Ok(Some(stored)) = local_storage.get_item("omon_rooms") {
                        if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&stored) {
                            if !parsed.is_empty() {
                                *rooms.write() = parsed;
                            }
                        }
                    }
                }
            }
        }
    });

    // Poll global online users every 3 seconds
    let _online_polling = use_resource(move || async move {
        let client = reqwest::Client::new();
        let host = server_url();
        let poll_url = format!("{}/online", host.trim_end_matches('/'));

        loop {
            if let Ok(res) = client.get(&poll_url).send().await {
                if let Ok(map) = res.json::<HashMap<String, String>>().await {
                    *global_online_users.write() = map;
                }
            }

            // Cross-platform sleep (3 seconds)
            #[cfg(target_arch = "wasm32")]
            {
                gloo_timers::future::TimeoutFuture::new(3000).await;
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            }
        }
    });

    // Active websocket connection manager
    let _ws_resource = use_resource(move || async move {
        let user = auth_data();
        let room = current_room();
        let host = server_url();

        // Only connect if the user is authenticated
        let Some(ref auth) = user else {
            return;
        };

        // Reset previous connection state
        *ws_sender.write() = None;
        messages.write().clear();
        *connection_status.write() = WsStatus::Connecting;

        let ws_base = get_ws_url(&host);
        let ws_endpoint = format!("{}/chat/{}?token={}", ws_base, room, auth.access_token);

        // Create a channel for receiving WS events in Dioxus task context
        let (event_tx, mut event_rx) = futures::channel::mpsc::unbounded::<api::WsEvent>();

        match connect_websocket(&ws_endpoint, event_tx).await {
            Ok(sender) => {
                *ws_sender.write() = Some(sender);
            }
            Err(err) => {
                *connection_status.write() = WsStatus::Error(err);
                return;
            }
        }

        // Run the event loop directly inside the resource future
        use futures::StreamExt;
        let mut msg_list = messages;
        let mut status_signal = connection_status;
        while let Some(event) = event_rx.next().await {
            match event {
                api::WsEvent::Connected => {
                    *status_signal.write() = WsStatus::Connected;
                }
                api::WsEvent::Message(msg) => {
                    msg_list.write().push(msg);
                }
                api::WsEvent::Disconnected => {
                    *status_signal.write() = WsStatus::Disconnected;
                }
                api::WsEvent::Error(err) => {
                    *status_signal.write() = WsStatus::Error(err);
                }
            }
        }
    });

    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: MAIN_CSS }

        // Dynamic theme wrapper
        div {
            class: if is_dark() { "theme-container theme-dark" } else { "theme-container theme-light" },

            // Animated glow background orbs
            div { class: "bg-glow-orb orb-1" }
            div { class: "bg-glow-orb orb-2" }

            match auth_data() {
                Some(data) => rsx! {
                    ChatView {
                        auth: data,
                        rooms,
                        current_room,
                        messages,
                        ws_sender,
                        connection_status,
                        global_online_users,
                        is_dark,
                        on_logout: move |_| {
                            *ws_sender.write() = None;
                            *auth_data.write() = None;
                            *connection_status.write() = WsStatus::Disconnected;
                        }
                    }
                },
                None => rsx! {
                    LoginView {
                        server_url,
                        is_dark,
                        on_login_success: move |data: AuthData| {
                            *auth_data.write() = Some(data);
                        }
                    }
                }
            }
        }
    }
}
