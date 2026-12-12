use laravel::http::client;
use laravel::notification;
use serde::{Deserialize, Serialize};

/// Sends notifications to a Discord channel through a webhook. The route
/// is the webhook URL.
#[derive(Clone, Copy)]
pub struct Discord;

/// A Discord webhook message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordMessage {
    pub content: String,
    /// Overrides the webhook's display name for this message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
}

impl DiscordMessage {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            username: None,
        }
    }

    pub fn username(mut self, username: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self
    }
}

#[notification::channel(name = "discord")]
impl Discord {
    async fn send(webhook_url: String, message: DiscordMessage) -> laravel::Result<()> {
        client::post(webhook_url)
            .redact_url()
            .json(&message)
            .ensure_successful()
            .await?;

        Ok(())
    }

    fn check(message: &DiscordMessage) -> laravel::Result<()> {
        if message.content.chars().count() > 2000 {
            return Err(laravel::abort_with(
                500,
                "a Discord message holds at most 2,000 characters",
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
        assert!(Discord::check(&DiscordMessage::new("hello")).is_ok());
        assert!(Discord::check(&DiscordMessage::new("a".repeat(2000))).is_ok());
        assert!(Discord::check(&DiscordMessage::new("a".repeat(2001))).is_err());
    }
}
