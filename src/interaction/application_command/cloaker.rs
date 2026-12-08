use std::borrow::Cow;
use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::sync::LazyLock;

use infra::discord::command::Command;
use thiserror::Error;
use twilight_mention::Mention;
use twilight_mention::fmt::{CommandMention, MentionFormat};
use twilight_model::application::command::{CommandOption, CommandType};
use twilight_model::application::interaction::application_command::{
    CommandData, CommandDataOption, CommandOptionValue
};
use twilight_model::application::interaction::{Interaction, InteractionContextType};
use twilight_model::channel::message::MessageFlags;
use twilight_model::guild::Permissions;
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};
use twilight_model::id::Id;
use twilight_model::id::marker::{CommandMarker, UserMarker};
use twilight_util::builder::InteractionResponseDataBuilder;
use twilight_util::builder::command::UserBuilder;

use super::COMMANDS_REGISTER;
use crate::assets::templates::cloaker;
use crate::interaction::application_command::{
    CommandParseError, HandleApplicationCommandError, update_defer_msg
};
use crate::interaction::defer;
use crate::takedown::{TakedownFail, TakedownSuccess, TakedownType};
use crate::{APPLICATION_ID, BOT_USER_ID, STATE, takedown};

pub static ID: LazyLock<Id<CommandMarker>> = LazyLock::new(|| COMMANDS_REGISTER.cloaker.id);
pub static MENTION: LazyLock<MentionFormat<CommandMention>> =
    macros::command_mention![command CloakerCommand];

#[derive(Debug)]
pub struct CloakerCommand {
    target_id: Id<UserMarker>
}

impl Command for CloakerCommand {
    type ActionError = HandleApplicationCommandError;
    type ParseError = CommandParseError;

    const DEFAULT_PERMISSIONS: Option<Permissions> = Some(Permissions::MOVE_MEMBERS);
    const DESCRIPTION: &str = "Take down your friends!";
    const NAME: &str = "cloaker";

    fn contexts() -> Option<Vec<InteractionContextType>> {
        Some(vec![InteractionContextType::Guild])
    }

    fn options() -> Vec<CommandOption> {
        vec![UserBuilder::new("target", "User to take down.").required(true).build()]
    }

    async fn action(self, interaction: Interaction) -> Result<(), HandleApplicationCommandError> {
        let guild_id = interaction.guild_id.ok_or(CloakerActionError::NotInGuild)?;
        let author_id = interaction.author_id().ok_or(CloakerActionError::NoAuthor)?;
        defer::ephemeral(STATE.discord_client.interaction(APPLICATION_ID), &interaction).await?;

        let content = match takedown::takedown(self.target_id, guild_id, TakedownType::Called {
            caller_id: author_id
        })
        .await
        {
            Ok(TakedownSuccess { .. }) => {
                cloaker::success(self.target_id.mention(), crate::assets::QUOTES.cloaker.success)
                    .to_string()
            }
            Err(TakedownFail::Countered { by_id, .. }) => {
                cloaker::countered(by_id.mention(), crate::assets::QUOTES.cloaker.countered)
                    .to_string()
            }
            Err(fail) => cloaker::fail::template(
                std::fmt::from_fn(|f| match &fail {
                    TakedownFail::Countered { .. } => unreachable!(),
                    TakedownFail::Join(_) => write!(f, "{}", cloaker::fail::join()),
                    TakedownFail::MissingPermissions => {
                        write!(f, "{}", cloaker::fail::missing_perms())
                    }
                    TakedownFail::NotFound => write!(f, "{}", cloaker::fail::not_found()),
                    TakedownFail::Fled => write!(f, "{}", cloaker::fail::fled()),
                    TakedownFail::Immune => write!(f, "{}", cloaker::fail::immune()),
                    TakedownFail::Rejected => {
                        write!(f, "{}", cloaker::fail::rejected(BOT_USER_ID.mention()))
                    }
                    TakedownFail::Client(err) => write!(f, "{}", cloaker::fail::other(err)),
                    TakedownFail::Audio(err) => write!(f, "{}", cloaker::fail::other(err)),
                    TakedownFail::SelfTarget => {
                        write!(f, "{}", cloaker::fail::self_target(BOT_USER_ID.mention()))
                    }
                    TakedownFail::Database(_) => {
                        write!(f, "{}", cloaker::fail::other("could not load guild configuration"))
                    }
                }),
                crate::assets::QUOTES.cloaker.fail
            )
            .to_string()
        };

        update_defer_msg(STATE.discord_client.interaction(APPLICATION_ID), &interaction, &content)
            .await?;
        Ok(())
    }

    fn parse_data(data: CommandData) -> Result<Self, Self::ParseError> {
        let mut target: Option<Id<UserMarker>> = None;
        for option in data.options {
            let CommandDataOption { name, value } = option;
            match name.as_str() {
                "target" => match value {
                    CommandOptionValue::User(u) => target = Some(u),
                    value => {
                        return Err(CommandParseError::IncorrectFieldType {
                            command: Self::NAME.into(),
                            field: name,
                            value
                        });
                    }
                },
                _n => {
                    return Err(CommandParseError::UnknownField {
                        command: Self::NAME.into(),
                        field: name
                    });
                }
            }
        }

        if let Some(resolved) = &data.resolved {
            if let Some(user_id) = resolved.users.keys().next() {
                target = Some(*user_id);
            }

            if let Some(message) = resolved.messages.values().next() {
                target = Some(message.author.id);
            }
        }

        match target {
            None => Err(CommandParseError::MissingField {
                command: Self::NAME.into(),
                field: "target".into()
            }),
            Some(target) => Ok(CloakerCommand { target_id: target })
        }
    }
}

pub struct CloakerUserCommand(CloakerCommand);

impl Command for CloakerUserCommand {
    type ActionError = HandleApplicationCommandError;
    type ParseError = CommandParseError;

    const COMMAND_TYPE: CommandType = CommandType::User;
    const DEFAULT_PERMISSIONS: Option<Permissions> = CloakerCommand::DEFAULT_PERMISSIONS;
    const NAME: &str = CloakerCommand::NAME;

    fn contexts() -> Option<Vec<InteractionContextType>> {
        CloakerCommand::contexts()
    }

    async fn action(self, interaction: Interaction) -> Result<(), Self::ActionError> {
        self.0.action(interaction).await
    }

    fn parse_data(data: CommandData) -> Result<Self, Self::ParseError> {
        CloakerCommand::parse_data(data).map(Self)
    }
}

pub struct CloakerMessageCommand(CloakerCommand);

impl Command for CloakerMessageCommand {
    type ActionError = HandleApplicationCommandError;
    type ParseError = CommandParseError;

    const COMMAND_TYPE: CommandType = CommandType::Message;
    const DEFAULT_PERMISSIONS: Option<Permissions> = CloakerCommand::DEFAULT_PERMISSIONS;
    const NAME: &str = CloakerCommand::NAME;

    fn contexts() -> Option<Vec<InteractionContextType>> {
        CloakerCommand::contexts()
    }

    async fn action(self, interaction: Interaction) -> Result<(), Self::ActionError> {
        self.0.action(interaction).await
    }

    fn parse_data(data: CommandData) -> Result<Self, Self::ParseError> {
        CloakerCommand::parse_data(data).map(Self)
    }
}

#[derive(Debug, Error)]
pub enum CloakerActionError {
    #[error("not in guild")]
    NotInGuild,

    #[error("author not found")]
    NoAuthor
}
