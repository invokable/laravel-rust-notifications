use laravel::config::Section;
use laravel::http::client;
use laravel::notification;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// LINE Messaging API settings. Create a Messaging API channel in the
/// LINE Developers console and issue a channel access token.
#[derive(Debug, Clone, Section)]
pub struct LineConfig {
    #[env("LINE_CHANNEL_ACCESS_TOKEN", default = "")]
    pub channel_access_token: String,
}

/// Sends notifications through the LINE Messaging API push endpoint. The
/// route is the recipient's LINE user ID (or a group or room ID the
/// channel has joined).
#[derive(Clone, Copy)]
pub struct Line;

/// A LINE text message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineMessage {
    pub text: String,
}

impl LineMessage {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

#[notification::channel(name = "line")]
impl Line {
    async fn send(user_id: String, message: LineMessage) -> laravel::Result<()> {
        let token = laravel::config()
            .section::<LineConfig>()
            .channel_access_token
            .clone();
        if token.is_empty() {
            return Err(laravel::abort_with(
                500,
                "LINE_CHANNEL_ACCESS_TOKEN is not set",
            ));
        }

        client::post("https://api.line.me/v2/bot/message/push")
            .token(token)
            .json(&json!({
                "to": user_id,
                "messages": [{ "type": "text", "text": message.text }],
            }))
            .ensure_successful()
            .await?;

        Ok(())
    }

    fn check(message: &LineMessage) -> laravel::Result<()> {
        if message.text.chars().count() > 5000 {
            return Err(laravel::abort_with(
                500,
                "a LINE text message holds at most 5,000 characters",
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_enforces_the_character_limit() {
        assert!(Line::check(&LineMessage::new("hello")).is_ok());
        assert!(Line::check(&LineMessage::new("a".repeat(5000))).is_ok());
        assert!(Line::check(&LineMessage::new("a".repeat(5001))).is_err());
    }
}
