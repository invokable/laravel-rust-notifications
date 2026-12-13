# laravel-rust-notify

Additional notification channels for [Laravel for Rust](https://laravel.com/rust),
in one crate. Laravel ships mail, SMS, and Slack; this package adds the rest.

| Channel | Route | Configuration | Limit |
| --- | --- | --- | --- |
| Discord | Webhook URL | — | 2,000 characters |
| LINE | LINE user ID (or group/room ID) | `LINE_CHANNEL_ACCESS_TOKEN` | 5,000 characters |
| Telegram | Chat ID | `TELEGRAM_BOT_TOKEN` | 4,096 characters |

## Installation

```shell
cargo add laravel-rust-notify
```

Only compile the channels you use:

```shell
cargo add laravel-rust-notify --no-default-features --features line
```

Register the service provider in `src/app.rs` so configuration sections
load from the environment:

```rust
use laravel::Application;
use laravel_rust_notify::NotificationsServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(NotificationsServiceProvider);
    })
```

## Usage

Add a `#[via(..)]` method to the notification, and implement
`Receives<..>` on the notifiable to say where messages go:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_rust_notify::{Discord, DiscordMessage, Line, LineMessage};

#[notification]
impl InvoicePaid {
    #[via(Discord)]
    fn discord(&self, _user: &User) -> DiscordMessage {
        DiscordMessage::new(format!("Invoice #{} is paid.", self.invoice.id))
    }

    #[via(Line)]
    fn line(&self, _user: &User) -> LineMessage {
        LineMessage::new(format!("Invoice #{} is paid.", self.invoice.id))
    }
}

impl Receives<Discord> for User {
    fn route(&self) -> Option<String> {
        self.discord_webhook_url.clone()
    }
}

impl Receives<Line> for User {
    fn route(&self) -> Option<String> {
        self.line_user_id.clone()
    }
}
```

Channels are included whenever `route` returns `Some`, can be selected
per recipient with the `channels` method, queue like built-in channels,
and are recorded by `notification::fake()` — see the
[notifications guide](https://github.com/laravel/rust-framework/blob/0.x/docs/notifications.md).

Discord messages can carry embeds and file attachments, and arbitrary
webhook options through `with` — Components v2 needs the `flags` option
(`1 << 15`) alongside `components`:

```rust
use laravel_rust_notify::{DiscordAttachment, DiscordMessage};

DiscordMessage::create().with(serde_json::json!({
    "flags": 1 << 15,
    "components": [
        { "type": 10, "content": "**AI Credits**: 1234" },
    ],
}))

DiscordMessage::new("see attached")
    .embed(serde_json::json!({ "title": "Report" }))
    .file(DiscordAttachment::new(csv_bytes, "report.csv"))
```

## License

MIT
