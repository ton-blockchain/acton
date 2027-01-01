use tgbot::{
    api::Client,
    handler::{LongPoll, UpdateHandler},
    types::{GetBot, MessageData, SendMessage, Update, UpdateType},
};

struct Handler {
    client: Client,
    username: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let token = std::env::var("TELOXIDE_TOKEN")
        .map_err(|_| "Set TELOXIDE_TOKEN to the Telegram bot token")?;
    let client = Client::new(token)?;
    let username = client
        .execute(GetBot)
        .await
        .map_err(|_| "Failed to get the Telegram bot identity")?
        .username
        .ok_or("The Telegram bot has no username")?;
    let poll = LongPoll::new(client.clone(), Handler { client, username });

    tokio::select! {
        () = poll.run() => {}
        result = tokio::signal::ctrl_c() => result?,
    }

    Ok(())
}

impl UpdateHandler for Handler {
    async fn handle(&self, update: Update) {
        let UpdateType::Message(message) = update.update_type else {
            return;
        };
        let MessageData::Text(text) = &message.data else {
            return;
        };
        let Some(reply) = command_reply(&text.data, &self.username) else {
            return;
        };

        let request = SendMessage::new(message.chat.get_id(), reply);
        if self.client.execute(request).await.is_err() {
            eprintln!("Failed to send Telegram command reply");
        }
    }
}

/// In group chats a command may be addressed to another bot.
fn command_reply(text: &str, username: &str) -> Option<&'static str> {
    let command = text.split(char::is_whitespace).next()?.strip_prefix('/')?;
    let name = match command.split_once('@') {
        Some((name, target)) if username.eq_ignore_ascii_case(target) => name,
        Some(_) => return None,
        None => command,
    };

    match name {
        "start" => Some("Hello, world!"),
        "help" => Some("Available commands:\n\n/start — say hello\n/help — show help"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::command_reply;

    #[test]
    fn replies_to_direct_and_addressed_commands() {
        assert_eq!(command_reply("/start ref", "MyBot"), Some("Hello, world!"));
        assert_eq!(
            command_reply("/help@mybot", "MyBot"),
            Some("Available commands:\n\n/start — say hello\n/help — show help"),
        );
        assert_eq!(command_reply("/start@OtherBot", "MyBot"), None);
        assert_eq!(command_reply(" /start", "MyBot"), None);
        assert_eq!(command_reply("/ start", "MyBot"), None);
        assert_eq!(command_reply("hello", "MyBot"), None);
    }
}
