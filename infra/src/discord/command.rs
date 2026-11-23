use twilight_model::application::command::{
    Command as TwilightCommand, CommandOption, CommandType
};
use twilight_model::application::interaction::InteractionContextType;
use twilight_model::guild::Permissions;
use twilight_util::builder::command::CommandBuilder;

pub trait Command {
    const NAME: &str;
    const DESCRIPTION: &str = "";
    const COMMAND_TYPE: CommandType = CommandType::ChatInput;
    const DEFAULT_PERMISSIONS: Option<Permissions> = None;

    fn options() -> Vec<CommandOption> {
        Vec::new()
    }

    fn contexts() -> Option<Vec<InteractionContextType>> {
        None
    }

    fn as_twilight_command() -> TwilightCommand {
        TwilightCommand {
            contexts: Self::contexts(),
            default_member_permissions: Self::DEFAULT_PERMISSIONS,
            options: Self::options(),
            ..CommandBuilder::new(Self::NAME, Self::DESCRIPTION, Self::COMMAND_TYPE).build()
        }
    }
}
