use twilight_http::error::Error as TwilightHttpError;
use twilight_http::response::DeserializeBodyError;
use twilight_model::application::command::{
    Command as TwilightCommand, CommandOption, CommandType
};
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionContextType};
use twilight_model::guild::Permissions;
use twilight_util::builder::command::CommandBuilder;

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

    type ActionError;
    fn action(
        self,
        interaction: Interaction
    ) -> impl Future<Output = Result<(), Self::ActionError>> + Send;

    type ParseError;
    fn parse_data(data: CommandData) -> Result<Self, Self::ParseError>;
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
