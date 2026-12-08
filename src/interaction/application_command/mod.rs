use std::sync::LazyLock;

use derive_more::From;
use infra::diagnostics::panic::ExpectReport;
pub use infra::discord::command::parse::CommandParseError;
pub use infra::discord::interaction::response::{
    UpdateDeferError, update_defer_embeds, update_defer_msg
};
use twilight_http::response::DeserializeBodyError;
use twilight_model::application::interaction::{Interaction, InteractionData};

use crate::interaction::application_command::cloaker::{
    CloakerActionError, CloakerCommand, CloakerMessageCommand, CloakerUserCommand
};
use crate::interaction::application_command::config::{ConfigActionError, ConfigCommand};
use crate::interaction::application_command::counter::{
    CounterActionError, CounterCommand, CounterMessageCommand, CounterUserCommand
};
use crate::interaction::application_command::help::HelpCommand;
use crate::interaction::application_command::ranks::{RanksActionError, RanksCommand};
use crate::interaction::{DeferError, HandleInteractionError};
use crate::{APPLICATION_ID, STATE};

pub(super) mod cloaker;
pub(super) mod config;
pub(super) mod counter;
pub(super) mod help;
pub(super) mod ranks;

#[derive(macros::Commands)]
pub struct Commands {
    pub cloaker: CloakerCommand,
    pub cloaker_user: CloakerUserCommand,
    pub cloaker_message: CloakerMessageCommand,
    pub config: ConfigCommand,
    pub counter: CounterCommand,
    pub counter_user: CounterUserCommand,
    pub counter_message: CounterMessageCommand,
    pub help: HelpCommand,
    pub ranks: RanksCommand
}

pub static COMMANDS_REGISTER: LazyLock<CommandsRegister> = LazyLock::new(|| {
    tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current()
            .block_on(CommandsRegister::register(STATE.discord_client.interaction(APPLICATION_ID)))
            .expect_report("could not register commands")
    })
});

#[derive(Debug, From)]
pub enum HandleApplicationCommandError {
    Database(sqlx::Error),
    Parse(CommandParseError),
    NoApplicationCommand,

    ConfigAction(ConfigActionError),
    CloakerAction(CloakerActionError),
    CounterAction(CounterActionError),
    RanksAction(RanksActionError),

    Defer(DeferError),
    UpdateDefer(UpdateDeferError),

    Http(twilight_http::Error),
    DeserializeBody(DeserializeBodyError)
}

pub async fn handle_application_command(
    mut interaction: Interaction
) -> Result<(), HandleInteractionError> {
    let Some(InteractionData::ApplicationCommand(data)) = interaction.data.take()
    else {
        return Err(HandleApplicationCommandError::NoApplicationCommand.into());
    };

    Commands::handle_application_command(interaction, *data).await?;
    Ok(())
}
