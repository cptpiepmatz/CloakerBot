use derive_more::From;

use crate::interaction::application_command::{
    CommandsDispatchError, HandleApplicationCommandError
};
use crate::interaction::application_command_autocomplete::HandleApplicationCommandAutocompleteError;
use crate::interaction::message_component::HandleMessageComponentError;

mod application_command;
mod application_command_autocomplete;
pub(crate) mod message_component;
mod modal_submit;

pub(crate) use application_command::handle_application_command;
pub use application_command::{COMMANDS_REGISTER, CommandsRegister};
pub(crate) use application_command_autocomplete::handle_application_command_autocomplete;
pub use infra::discord::interaction::defer::{self, DeferError};
pub(crate) use message_component::handle_message_component;
pub(crate) use modal_submit::handle_modal_submit;

pub mod command_mentions {
    pub use super::application_command::cloaker::MENTION as CLOAKER;
    pub use super::application_command::config::MENTION as CONFIG;
    pub use super::application_command::counter::MENTION as COUNTER;
    pub use super::application_command::help::MENTION as HELP;
    pub use super::application_command::ranks::MENTION as RANKS;
}

#[derive(Debug, From)]
pub enum HandleInteractionError {
    MessageComponent(HandleMessageComponentError),
    ModalSubmit(modal_submit::HandleModalSubmitError),
    ApplicationCommand(HandleApplicationCommandError),
    ApplicationCommandDispatch(CommandsDispatchError),
    ApplicationCommandAutocomplete(HandleApplicationCommandAutocompleteError)
}
