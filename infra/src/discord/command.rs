use twilight_http::error::Error as TwilightHttpError;
use twilight_http::response::DeserializeBodyError;
use twilight_mention::Mention;
use twilight_mention::fmt::{CommandMention, MentionFormat};
use twilight_model::application::command::{
    Command as TwilightCommand, CommandOption, CommandType
};
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionContextType};
use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::CommandMarker;
use twilight_util::builder::command::CommandBuilder;

pub mod parse;

pub trait Command: Sized {
    const NAME: &str;
    const DESCRIPTION: &str = "";
    const COMMAND_TYPE: CommandType = CommandType::ChatInput;
    const DEFAULT_PERMISSIONS: Option<Permissions> = None;

    fn contexts() -> Option<Vec<InteractionContextType>> {
        None
    }

    fn options() -> Vec<CommandOption> {
        Vec::new()
    }

    fn build_twilight_command() -> TwilightCommand {
        TwilightCommand {
            contexts: Self::contexts(),
            default_member_permissions: Self::DEFAULT_PERMISSIONS,
            options: Self::options(),
            ..CommandBuilder::new(Self::NAME, Self::DESCRIPTION, Self::COMMAND_TYPE).build()
        }
    }

    type ActionError: std::fmt::Debug;
    fn action(
        self,
        interaction: Interaction
    ) -> impl Future<Output = Result<(), Self::ActionError>> + Send;

    type ParseError: std::fmt::Debug;
    fn parse_data(data: CommandData) -> Result<Self, Self::ParseError>;
}

pub struct RegisteredCommand {
    pub name: String,
    pub description: String,
    pub id: Id<CommandMarker>,
    pub mention: MentionFormat<CommandMention>
}

#[derive(Debug, thiserror::Error)]
#[error("command {name:?} had no id")]
pub struct MissingCommandId {
    pub name: String
}

impl TryFrom<TwilightCommand> for RegisteredCommand {
    type Error = MissingCommandId;

    fn try_from(command: TwilightCommand) -> Result<Self, Self::Error> {
        let TwilightCommand { name, description, id, .. } = command;
        let id = id.ok_or_else(|| MissingCommandId { name: name.clone() })?;
        let mention = CommandMention::Command { id, name: name.clone() }.mention();

        Ok(Self { name, description, id, mention })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterCommandsError {
    #[error("could not register commands with Discord")]
    Http(#[from] TwilightHttpError),

    #[error("could not decode registered commands")]
    DeserializeBody(#[from] DeserializeBodyError),

    #[error("Discord returned an unknown command registration: {0:?}")]
    UnknownCommand(TwilightCommand),

    #[error("Discord did not return all required command registrations: {0:?}")]
    MissingRegistries(Vec<TwilightCommand>)
}
