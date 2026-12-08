use std::error::Error;
use std::fmt::{Display, Formatter};
use std::sync::LazyLock;

use infra::discord::command::Command;
use thiserror::Error;
use twilight_mention::Mention;
use twilight_mention::fmt::{CommandMention, MentionFormat};
use twilight_model::application::command::CommandType;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionContextType};
use twilight_model::id::Id;
use twilight_model::id::marker::CommandMarker;

use super::COMMANDS_REGISTER;
use crate::assets::templates;
use crate::interaction::application_command::{CommandParseError, HandleApplicationCommandError};
use crate::interaction::{application_command, defer};
use crate::{APPLICATION_ID, STATE, takedown};

pub static ID: LazyLock<Id<CommandMarker>> = LazyLock::new(|| COMMANDS_REGISTER.counter.id);
pub static MENTION: LazyLock<MentionFormat<CommandMention>> =
    macros::command_mention![command CounterCommand];

pub struct CounterCommand;

impl Command for CounterCommand {
    type ActionError = HandleApplicationCommandError;
    type ParseError = CommandParseError;

    const DESCRIPTION: &str = "Counter an incoming takedown.";
    const NAME: &str = "counter";

    fn contexts() -> Option<Vec<InteractionContextType>> {
        Some(vec![InteractionContextType::Guild])
    }

    async fn action(self, interaction: Interaction) -> Result<(), HandleApplicationCommandError> {
        let guild_id = interaction.guild_id.ok_or(CounterActionError::NotInGuild)?;
        let author_id = interaction.author_id().ok_or(CounterActionError::NoAuthor)?;
        let result = takedown::counter::counter(guild_id, author_id);
        defer::ephemeral(STATE.discord_client.interaction(APPLICATION_ID), &interaction).await?;

        let content = match result {
            Ok(target_id) => templates::counter::success(
                target_id.mention(),
                crate::assets::QUOTES.counter.success
            )
            .to_string(),
            Err(()) => templates::counter::miss(crate::assets::QUOTES.counter.miss).to_string()
        };

        application_command::update_defer_msg(
            STATE.discord_client.interaction(APPLICATION_ID),
            &interaction,
            &content
        )
        .await?;

        Ok(())
    }

    fn parse_data(_data: CommandData) -> Result<Self, Self::ParseError> {
        Ok(CounterCommand)
    }
}

pub struct CounterUserCommand(CounterCommand);

impl Command for CounterUserCommand {
    type ActionError = HandleApplicationCommandError;
    type ParseError = CommandParseError;

    const COMMAND_TYPE: CommandType = CommandType::User;
    const NAME: &str = CounterCommand::NAME;

    fn contexts() -> Option<Vec<InteractionContextType>> {
        CounterCommand::contexts()
    }

    async fn action(self, interaction: Interaction) -> Result<(), Self::ActionError> {
        self.0.action(interaction).await
    }

    fn parse_data(data: CommandData) -> Result<Self, Self::ParseError> {
        CounterCommand::parse_data(data).map(Self)
    }
}

pub struct CounterMessageCommand(CounterCommand);

impl Command for CounterMessageCommand {
    type ActionError = HandleApplicationCommandError;
    type ParseError = CommandParseError;

    const COMMAND_TYPE: CommandType = CommandType::Message;
    const NAME: &str = CounterCommand::NAME;

    fn contexts() -> Option<Vec<InteractionContextType>> {
        CounterCommand::contexts()
    }

    async fn action(self, interaction: Interaction) -> Result<(), Self::ActionError> {
        self.0.action(interaction).await
    }

    fn parse_data(data: CommandData) -> Result<Self, Self::ParseError> {
        CounterCommand::parse_data(data).map(Self)
    }
}

#[derive(Debug, Error)]
pub enum CounterActionError {
    #[error("not in guild")]
    NotInGuild,

    #[error("no author found")]
    NoAuthor
}
