use dioxus::prelude::*;
use crate::api::{login, AuthData, LoginPayload};
use std::collections::HashMap;

#[component]
pub fn LoginView(
    mut server_url: Signal<String>,
    is_dark: Signal<bool>,
    on_login_success: EventHandler<AuthData>,
) -> Element {
    let mut email = use_signal(|| "".to_string());
    let mut password = use_signal(|| "".to_string());
    let mut error_msg = use_signal(|| None::<String>);
    let mut is_loading = use_signal(|| false);
    let mut show_config = use_signal(|| false);

    let handle_login = move |e: FormEvent| {
        e.prevent_default();
        spawn(async move {
            *is_loading.write() = true;
            *error_msg.write() = None;

            let payload = LoginPayload {
                email: email(),
                password: password(),
            };

            match login(&server_url(), payload).await {
                Ok(response) => {
                    if let Some(auth_data) = response.data {
                        // Check if this username is already active in any room
                        let host = server_url();
                        let check_url = format!("{}/online", host.trim_end_matches('/'));
                        let client = reqwest::Client::new();
                        
                        let is_already_active = if let Ok(res) = client.get(&check_url).send().await {
                            if let Ok(map) = res.json::<HashMap<String, String>>().await {
                                map.contains_key(&auth_data.user.username)
                            } else {
                                false
                            }
                        } else {
                            false
                        };

                        if is_already_active {
                            *is_loading.write() = false;
                            *error_msg.write() = Some("This user is already logged in on another device or tab!".to_string());
                        } else {
                            *is_loading.write() = false;
                            on_login_success.call(auth_data);
                        }
                    } else {
                        *is_loading.write() = false;
                        *error_msg.write() = Some("Server did not return authentication data".to_string());
                    }
                }
                Err(err) => {
                    *is_loading.write() = false;
                    *error_msg.write() = Some(err);
                }
            }
        });
    };

    rsx! {
        div { class: "auth-wrapper",
            div { class: "auth-card",
                div { class: "auth-header",
                    div {
                        style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 8px;",
                        h1 { class: "auth-logo", style: "margin: 0;", "OMON CHAT" }
                        button {
                            class: "theme-toggle-btn",
                            r#type: "button",
                            onclick: move |_| *is_dark.write() = !is_dark(),
                            if is_dark() { "☀️" } else { "🌙" }
                        }
                    }
                    p { class: "auth-subtitle", "Log in to connect with friends" }
                }

                if let Some(ref err) = error_msg() {
                    div { class: "error-banner",
                        span { "⚠️" }
                        span { "{err}" }
                    }
                }

                form {
                    onsubmit: handle_login,

                    div { class: "form-group",
                        label { class: "form-label", "Email Address" }
                        input {
                            class: "form-input",
                            r#type: "email",
                            placeholder: "you@example.com",
                            required: true,
                            value: email,
                            oninput: move |e| *email.write() = e.value(),
                        }
                    }

                    div { class: "form-group",
                        label { class: "form-label", "Password" }
                        input {
                            class: "form-input",
                            r#type: "password",
                            placeholder: "••••••••",
                            required: true,
                            value: password,
                            oninput: move |e| *password.write() = e.value(),
                        }
                    }

                    button {
                        class: "btn-primary",
                        r#type: "submit",
                        disabled: is_loading(),
                        if is_loading() {
                            div { class: "spinner" }
                            span { "Logging in..." }
                        } else {
                            span { "Sign In" }
                        }
                    }
                }

                button {
                    class: "config-toggle-btn",
                    onclick: move |_| *show_config.write() = !show_config(),
                    if show_config() { "Hide Server Connection" } else { "Advanced: Server Connection" }
                }

                if show_config() {
                    div { class: "config-box",
                        div { class: "form-group",
                            label { class: "form-label", "Backend Server URL" }
                            input {
                                class: "form-input",
                                r#type: "text",
                                value: server_url,
                                oninput: move |e| *server_url.write() = e.value(),
                            }
                        }
                    }
                }
            }
        }
    }
}
