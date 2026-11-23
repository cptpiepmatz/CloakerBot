use twilight_model::application::command::{
    Command as TwilightCommand, CommandOption, CommandType
};
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::application::interaction::{Interaction, InteractionContextType};
use twilight_model::guild::Permissions;
use twilight_util::builder::command::CommandBuilder;

pub trait Command<const NC: usize>: Sized {
    const NAME: &str;
    const DESCRIPTION: &str = "";
    const COMMAND_TYPE: CommandType = CommandType::ChatInput;
    const DEFAULT_PERMISSIONS: Option<Permissions> = None;
    const CONTEXTS: Option<[InteractionContextType; NC]> = None;

    fn options() -> Vec<CommandOption> {
        Vec::new()
    }

    fn as_twilight_command() -> TwilightCommand {
        TwilightCommand {
            contexts: Self::CONTEXTS.map(Vec::from),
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
