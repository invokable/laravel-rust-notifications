use laravel::config::Section;
use laravel::http::client;
use laravel::notification;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Telegram Bot API settings. Create a bot with BotFather to get a token.
#[derive(Debug, Clone, Section)]
pub struct TelegramConfig {
    #[env("TELEGRAM_BOT_TOKEN", default = "")]
    pub bot_token: String,
}

/// Sends notifications through a Telegram bot. The route is the chat ID.
#[derive(Clone, Copy)]
pub struct Telegram;

/// A Telegram text message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramMessage {
    pub text: String,
    /// `MarkdownV2` or `HTML`, when the text uses that formatting.
    pub parse_mode: Option<String>,
}

impl TelegramMessage {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            parse_mode: None,
        }
    }

    pub fn parse_mode(mut self, parse_mode: impl Into<String>) -> Self {
        self.parse_mode = Some(parse_mode.into());
        self
    }
}

#[notification::channel(name = "telegram")]
impl Telegram {
    async fn send(chat_id: String, message: TelegramMessage) -> laravel::Result<()> {
        let token = laravel::config()
            .section::<TelegramConfig>()
            .bot_token
            .clone();
        if token.is_empty() {
            return Err(laravel::abort_with(500, "TELEGRAM_BOT_TOKEN is not set"));
        }

        client::post(format!("https://api.telegram.org/bot{token}/sendMessage"))
            .redact_url()
            .json(&json!({
                "chat_id": chat_id,
                "text": message.text,
                "parse_mode": message.parse_mode,
            }))
            .ensure_successful()
            .await?;

        Ok(())
    }

    fn check(message: &TelegramMessage) -> laravel::Result<()> {
        if message.text.chars().count() > 4096 {
            return Err(laravel::abort_with(
                500,
                "a Telegram message holds at most 4,096 characters",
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
        assert!(Telegram::check(&TelegramMessage::new("hello")).is_ok());
        assert!(Telegram::check(&TelegramMessage::new("a".repeat(4096))).is_ok());
        assert!(Telegram::check(&TelegramMessage::new("a".repeat(4097))).is_err());
    }
}
