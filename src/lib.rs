//! Additional notification channels for Laravel for Rust.
//!
//! Laravel ships mail, SMS, and Slack channels. This package adds more in
//! one crate; enable only the ones you use through Cargo features
//! (`discord`, `line`, `telegram`; all three are on by default).
//!
//! Register the service provider in `src/app.rs` so the channels'
//! configuration sections load from the environment:
//!
//! ```ignore
//! use laravel::Application;
//! use laravel_rust_notify::NotificationsServiceProvider;
//!
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(NotificationsServiceProvider);
//!     })
//!     // ...
//! ```
//!
//! Then use a channel like any built-in one: add a `#[via(..)]` method to
//! the notification and implement `Receives<..>` on the notifiable to say
//! where messages go.
//!
//! ```ignore
//! use laravel::notification;
//! use laravel_rust_notify::{Discord, DiscordMessage};
//!
//! #[notification]
//! impl InvoicePaid {
//!     #[via(Discord)]
//!     fn discord(&self, _user: &User) -> DiscordMessage {
//!         DiscordMessage::new(format!("Invoice #{} is paid.", self.invoice.id))
//!     }
//! }
//! ```

#[cfg(feature = "discord")]
mod discord;
#[cfg(feature = "line")]
mod line;
#[cfg(feature = "telegram")]
mod telegram;

#[cfg(feature = "discord")]
pub use discord::{Discord, DiscordAttachment, DiscordMessage};
#[cfg(feature = "line")]
pub use line::{Line, LineConfig, LineMessage};
#[cfg(feature = "telegram")]
pub use telegram::{Telegram, TelegramConfig, TelegramMessage};

use laravel::config::{Config, Env};
use laravel::foundation::ServiceProvider;

/// Loads this package's configuration sections from the environment.
pub struct NotificationsServiceProvider;

impl ServiceProvider for NotificationsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }
}
