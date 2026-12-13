use laravel::http::client::{self, Attachment};
use laravel::notification;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Sends notifications to a Discord channel through a webhook. The route
/// is the webhook URL.
#[derive(Clone, Copy)]
pub struct Discord;

/// A file attached to a [`DiscordMessage`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordAttachment {
    pub content: Vec<u8>,
    pub filename: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub filetype: String,
}

impl DiscordAttachment {
    pub fn new(content: impl Into<Vec<u8>>, filename: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            filename: filename.into(),
            description: String::new(),
            filetype: String::new(),
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn filetype(mut self, filetype: impl Into<String>) -> Self {
        self.filetype = filetype.into();
        self
    }
}

/// A Discord webhook message.
///
/// Start from [`DiscordMessage::new`] for plain content, or
/// [`DiscordMessage::create`] and build the message up with embeds,
/// attachments, and arbitrary webhook options through
/// [`DiscordMessage::with`]. Components v2 needs the `flags` option
/// (`1 << 15`) alongside `components`:
///
/// ```ignore
/// DiscordMessage::create().with(serde_json::json!({
///     "flags": 1 << 15,
///     "components": [
///         { "type": 10, "content": "**AI Credits**: 1234" },
///     ],
/// }))
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiscordMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Overrides the webhook's display name for this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub embeds: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<DiscordAttachment>,
    /// Arbitrary webhook options, merged over the fields above. This is
    /// how `flags`, `components`, `avatar_url`, `tts`, `allowed_mentions`,
    /// and anything else Discord accepts gets through.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub options: Map<String, Value>,
}

impl DiscordMessage {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
            ..Self::default()
        }
    }

    /// An empty message to build up with the builder methods.
    pub fn create() -> Self {
        Self::default()
    }

    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    pub fn username(mut self, username: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self
    }

    pub fn embed(mut self, embed: Value) -> Self {
        self.embeds.push(embed);
        self
    }

    pub fn embeds(mut self, embeds: Vec<Value>) -> Self {
        self.embeds = embeds;
        self
    }

    pub fn file(mut self, attachment: DiscordAttachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Merge arbitrary webhook options over the message, e.g. `flags` and
    /// `components` for Components v2. Accepts a JSON object; anything
    /// else is ignored.
    pub fn with(mut self, options: Value) -> Self {
        if let Value::Object(options) = options {
            self.options.extend(options);
        }
        self
    }

    fn is_valid(&self) -> bool {
        self.content.is_some()
            || !self.embeds.is_empty()
            || !self.attachments.is_empty()
            || self.options.contains_key("components")
            || self.options.contains_key("content")
            || self.options.contains_key("embeds")
    }

    /// The JSON payload sent to the webhook: the typed fields with the
    /// arbitrary options merged over them, empty parts left out.
    fn payload(&self) -> Value {
        let mut payload = Map::new();

        if let Some(content) = &self.content {
            payload.insert("content".into(), json!(content));
        }
        if let Some(username) = &self.username {
            payload.insert("username".into(), json!(username));
        }
        if !self.embeds.is_empty() {
            payload.insert("embeds".into(), json!(self.embeds));
        }
        if !self.attachments.is_empty() {
            let attachments: Vec<Value> = self
                .attachments
                .iter()
                .enumerate()
                .map(|(id, attachment)| {
                    json!({
                        "id": id,
                        "description": attachment.description,
                        "filename": attachment.filename,
                    })
                })
                .collect();
            payload.insert("attachments".into(), json!(attachments));
        }

        payload.extend(self.options.clone());

        Value::Object(payload)
    }
}

#[notification::channel(name = "discord")]
impl Discord {
    async fn send(webhook_url: String, message: DiscordMessage) -> laravel::Result<()> {
        let payload = message.payload();

        // Components only render when the webhook is told to expect them.
        let webhook_url = if payload.get("components").is_some() {
            let separator = if webhook_url.contains('?') { '&' } else { '?' };
            format!("{webhook_url}{separator}with_components=true")
        } else {
            webhook_url
        };

        let request = client::post(webhook_url).redact_url();

        if message.attachments.is_empty() {
            request.json(&payload).ensure_successful().await?;
        } else {
            // Files go as multipart parts next to the JSON payload.
            let mut request = request.form([("payload_json", payload.to_string())]);

            for (id, attachment) in message.attachments.into_iter().enumerate() {
                let mut file = Attachment::from_data(attachment.content, attachment.filename);
                if !attachment.filetype.is_empty() {
                    file = file.mime(attachment.filetype);
                }
                request = request.attach(&format!("files[{id}]"), file);
            }

            request.ensure_successful().await?;
        }

        Ok(())
    }

    fn check(message: &DiscordMessage) -> laravel::Result<()> {
        if !message.is_valid() {
            return Err(laravel::abort_with(
                500,
                "a Discord message needs content, embeds, components, or attachments",
            ));
        }

        // Validate the final payload, so options overriding content or
        // components are checked too. The top-level content limit is
        // always 2,000; Components v2 instead caps the total content of
        // all Text Display components at 4,000.
        let payload = message.payload();

        if payload
            .get("content")
            .and_then(Value::as_str)
            .is_some_and(|content| content.chars().count() > 2000)
        {
            return Err(laravel::abort_with(
                500,
                "a Discord message holds at most 2000 characters",
            ));
        }

        if let Some(components) = payload.get("components")
            && text_display_length(components) > 4000
        {
            return Err(laravel::abort_with(
                500,
                "Text Display components hold at most 4000 characters in total",
            ));
        }

        Ok(())
    }
}

/// Total characters across every Text Display component (type 10),
/// including ones nested in containers and sections.
fn text_display_length(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.iter().map(text_display_length).sum(),
        Value::Object(map) => {
            let own = if map.get("type").and_then(Value::as_u64) == Some(10) {
                map.get("content")
                    .and_then(Value::as_str)
                    .map_or(0, |content| content.chars().count())
            } else {
                0
            };
            own + map.values().map(text_display_length).sum::<usize>()
        }
        _ => 0,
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

    #[test]
    fn check_caps_text_display_total_at_4000() {
        let long = "a".repeat(4000);
        let message = DiscordMessage::create().with(json!({
            "flags": 1 << 15,
            "components": [{ "type": 10, "content": long }],
        }));
        assert!(Discord::check(&message).is_ok());

        // Nested in a container, and summed across components.
        let message = DiscordMessage::create().with(json!({
            "flags": 1 << 15,
            "components": [{
                "type": 17,
                "components": [
                    { "type": 10, "content": "a".repeat(2000) },
                    { "type": 10, "content": "a".repeat(2001) },
                ],
            }],
        }));
        assert!(Discord::check(&message).is_err());
    }

    #[test]
    fn check_keeps_content_limit_with_components_v2() {
        let message = DiscordMessage::new("a".repeat(2001)).with(json!({ "flags": 1 << 15 }));
        assert!(Discord::check(&message).is_err());

        // Options overriding content are checked as the final payload.
        let message = DiscordMessage::new("hello").with(json!({ "content": "a".repeat(2001) }));
        assert!(Discord::check(&message).is_err());
    }

    #[test]
    fn check_requires_something_to_send() {
        assert!(Discord::check(&DiscordMessage::create()).is_err());
        assert!(Discord::check(&DiscordMessage::create().embed(json!({ "title": "hi" }))).is_ok());
        assert!(
            Discord::check(&DiscordMessage::create().with(json!({
                "flags": 1 << 15,
                "components": [{ "type": 10, "content": "hi" }],
            })))
            .is_ok()
        );
    }

    #[test]
    fn payload_merges_options_over_the_typed_fields() {
        let message = DiscordMessage::new("hello")
            .username("bot")
            .embed(json!({ "title": "hi" }))
            .with(json!({ "flags": 1 << 15, "content": "overridden" }));

        let payload = message.payload();

        assert_eq!(payload["content"], "overridden");
        assert_eq!(payload["username"], "bot");
        assert_eq!(payload["embeds"][0]["title"], "hi");
        assert_eq!(payload["flags"], 1 << 15);
        assert!(payload.get("attachments").is_none());
    }

    #[test]
    fn payload_lists_attachment_metadata() {
        let message = DiscordMessage::create()
            .file(DiscordAttachment::new(b"png".to_vec(), "chart.png").description("a chart"))
            .file(DiscordAttachment::new(b"csv".to_vec(), "data.csv"));

        let payload = message.payload();

        assert_eq!(payload["attachments"][0]["id"], 0);
        assert_eq!(payload["attachments"][0]["filename"], "chart.png");
        assert_eq!(payload["attachments"][0]["description"], "a chart");
        assert_eq!(payload["attachments"][1]["id"], 1);
        assert_eq!(payload["attachments"][1]["filename"], "data.csv");
    }
}
