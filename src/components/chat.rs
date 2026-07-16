use dioxus::prelude::*;
use futures::channel::mpsc::UnboundedSender;
use std::collections::HashMap;
use crate::api::AuthData;
use crate::WsStatus;

#[component]
pub fn ChatView(
    auth: AuthData,
    mut rooms: Signal<Vec<String>>,
    mut current_room: Signal<String>,
    messages: Signal<Vec<String>>,
    ws_sender: Signal<Option<UnboundedSender<String>>>,
    connection_status: Signal<WsStatus>,
    global_online_users: Signal<HashMap<String, String>>,
    is_dark: Signal<bool>,
    on_logout: EventHandler<()>,
) -> Element {
    let mut message_input = use_signal(|| "".to_string());
    
    // Add Room state
    let mut show_add_room = use_signal(|| false);
    let mut new_room_name = use_signal(|| "".to_string());

    let handle_send = move |e: FormEvent| {
        e.prevent_default();
        let content = message_input();
        if content.trim().is_empty() {
            return;
        }

        if let Some(ref sender) = *ws_sender.read() {
            if sender.unbounded_send(content.clone()).is_ok() {
                message_input.write().clear();
            }
        }
    };

    let initials = {
        let name = auth.user.username.clone();
        if name.len() >= 2 {
            name[..2].to_uppercase()
        } else {
            name.to_uppercase()
        }
    };

    rsx! {
        div { class: "chat-layout",
            // Sidebar
            div { class: "chat-sidebar",
                div { class: "sidebar-header",
                    div { class: "sidebar-logo", "OMON CHAT" }
                }

                div { class: "sidebar-content",
                    // Header for Chat Rooms with Add (+) button
                    div {
                        style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; padding-right: 8px;",
                        span { class: "sidebar-section-title", style: "margin: 0;", "Chat Rooms" }
                        button {
                            style: "background: none; border: none; color: var(--text-muted); cursor: pointer; font-size: 1.25rem; line-height: 1; display: flex; align-items: center;",
                            onclick: move |_| *show_add_room.write() = !show_add_room(),
                            "+"
                        }
                    }

                    // Input Form to Add New Room
                    if show_add_room() {
                        div {
                            style: "display: flex; gap: 8px; margin-bottom: 16px; padding: 4px;",
                            input {
                                class: "form-input",
                                style: "padding: 8px 12px; font-size: 0.85rem;",
                                placeholder: "Room name...",
                                value: new_room_name,
                                oninput: move |e| *new_room_name.write() = e.value(),
                            }
                            button {
                                class: "btn-primary",
                                style: "width: auto; padding: 8px 12px; font-size: 0.85rem; height: auto; white-space: nowrap;",
                                onclick: move |_| {
                                    let mut rooms = rooms;
                                    let name = new_room_name().trim().to_lowercase().replace(' ', "-");
                                    if !name.is_empty() && !rooms.read().contains(&name) {
                                        rooms.write().push(name.clone());
                                        
                                        // Persist custom rooms to local storage
                                        #[cfg(target_arch = "wasm32")]
                                        {
                                            if let Some(window) = web_sys::window() {
                                                if let Ok(Some(local_storage)) = window.local_storage() {
                                                    if let Ok(serialized) = serde_json::to_string(&*rooms.read()) {
                                                        let _ = local_storage.set_item("omon_rooms", &serialized);
                                                    }
                                                }
                                            }
                                        }

                                        *current_room.write() = name;
                                        new_room_name.write().clear();
                                        *show_add_room.write() = false;
                                    }
                                },
                                "Create"
                            }
                        }
                    }

                    // Render Rooms
                    div { class: "room-list",
                        for room_id in rooms.read().iter() {
                            {
                                let r_id = room_id.clone();
                                rsx! {
                                    div {
                                        class: if current_room() == r_id { "room-item active" } else { "room-item" },
                                        onclick: move |_| *current_room.write() = r_id.clone(),
                                        span { class: "room-icon", "#" }
                                        span { "{r_id}" }
                                    }
                                }
                            }
                        }
                    }

                    // Global Online Users Section
                    div { class: "online-users-section",
                        div { class: "sidebar-section-title", "Online ({global_online_users().len()})" }
                        div { class: "online-users-list",
                            for (user , room) in global_online_users().iter() {
                                {
                                    let user_initials = if user.len() >= 2 {
                                        user[..2].to_uppercase()
                                    } else {
                                        user.to_uppercase()
                                    };
                                    rsx! {
                                        div { class: "online-user-item",
                                            div { class: "online-user-avatar", "{user_initials}" }
                                            div {
                                                style: "display: flex; flex-direction: column; gap: 2px; overflow: hidden; flex: 1;",
                                                span { class: "online-user-name", "{user}" }
                                                span {
                                                    style: "font-size: 0.72rem; color: var(--text-muted); text-overflow: ellipsis; overflow: hidden; white-space: nowrap;",
                                                    "#{room}"
                                                }
                                            }
                                            div { class: "online-indicator-dot" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "sidebar-footer",
                    div { class: "user-profile",
                        div { class: "avatar", "{initials}" }
                        div { class: "profile-info",
                            div { class: "profile-name", "{auth.user.username}" }
                            div { class: "profile-role", "{auth.user.role}" }
                        }
                    }
                    button {
                        class: "btn-logout",
                        onclick: move |_| on_logout.call(()),
                        title: "Log out",
                        "🚪"
                    }
                }
            }

            // Main chat panel
            div { class: "chat-main",
                div { class: "chat-header",
                    div { class: "chat-header-info",
                        h2 { class: "chat-header-title", "#{current_room()}" }
                    }

                    div { class: "header-actions",
                        button {
                            class: "theme-toggle-btn",
                            onclick: move |_| *is_dark.write() = !is_dark(),
                            if is_dark() { "☀️" } else { "🌙" }
                        }

                        // Connection status badge
                        div { class: "connection-status",
                            match connection_status() {
                                WsStatus::Connected => rsx! {
                                    div { class: "status-dot connected" }
                                    span { "Connected" }
                                },
                                WsStatus::Connecting => rsx! {
                                    div { class: "status-dot connecting" }
                                    span { "Connecting..." }
                                },
                                WsStatus::Disconnected => rsx! {
                                    div { class: "status-dot disconnected" }
                                    span { "Disconnected" }
                                },
                                WsStatus::Error(ref err) => rsx! {
                                    div { class: "status-dot disconnected" }
                                    span { "Error: {err}" }
                                }
                            }
                        }
                    }
                }

                // Messages Container
                div { class: "messages-container",
                    if messages.read().is_empty() {
                        div { class: "messages-empty",
                            span { class: "empty-icon", "💬" }
                            p { "No messages yet. Say hello in #{current_room()}!" }
                        }
                    } else {
                        for msg in messages.read().iter() {
                            {
                                if let Some(system_text) = msg.strip_prefix("SYSTEM: ") {
                                    if let Some(username) = system_text.strip_suffix(" joined the room") {
                                        if username == auth.user.username {
                                            rsx! { div { class: "message-system", "you joined chat" } }
                                        } else {
                                            rsx! { div { class: "message-system", "{system_text}" } }
                                        }
                                    } else if let Some(username) = system_text.strip_suffix(" left the room") {
                                        if username == auth.user.username {
                                            rsx! { div { class: "message-system", "you left chat" } }
                                        } else {
                                            rsx! { div { class: "message-system", "{system_text}" } }
                                        }
                                    } else {
                                        rsx! { div { class: "message-system", "{system_text}" } }
                                    }
                                } else if let Some((username, text)) = msg.split_once(": ") {
                                    if username == auth.user.username {
                                        rsx! {
                                            div { class: "message-wrapper me",
                                                div { class: "message-user", "You" }
                                                div { class: "message-bubble", "{text}" }
                                            }
                                        }
                                    } else {
                                        rsx! {
                                            div { class: "message-wrapper other",
                                                div { class: "message-user", "{username}" }
                                                div { class: "message-bubble", "{text}" }
                                            }
                                        }
                                    }
                                } else {
                                    // Fallback for raw text
                                    rsx! { div { class: "message-system", "{msg}" } }
                                }
                            }
                        }
                    }
                }

                // Chat Input Bar
                div { class: "chat-input-area",
                    form {
                        class: "chat-input-form",
                        onsubmit: handle_send,

                        input {
                            class: "chat-input",
                            r#type: "text",
                            placeholder: "Type a message in #{current_room()}...",
                            value: message_input,
                            oninput: move |e| *message_input.write() = e.value(),
                            disabled: ws_sender.read().is_none(),
                        }
                        button {
                            class: "btn-send",
                            r#type: "submit",
                            disabled: ws_sender.read().is_none(),
                            "➔"
                        }
                    }
                }
            }
        }
    }
}
