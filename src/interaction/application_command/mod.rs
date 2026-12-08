use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::sync::LazyLock;

use derive_more::From;
use infra::diagnostics::panic::ExpectReport;
use twilight_http::response::DeserializeBodyError;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::application::interaction::{Interaction, InteractionData};
use twilight_util::builder::embed::EmbedBuilder;
use twilight_validate::embed::EmbedValidationError;
use twilight_validate::message::MessageValidationError;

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

#[derive(Debug)]
pub enum TryFromInteractionError {
    NoApplicationCommand,
    MissingField { command: String, field: String },
    IncorrectFieldType { command: String, field: String, value: CommandOptionValue },
    IncorrectFieldValue { command: String, field: String, value: CommandOptionValue },
    UnknownField { command: String, field: String }
}

impl Display for TryFromInteractionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            TryFromInteractionError::NoApplicationCommand => write!(f, "no application command"),
            TryFromInteractionError::MissingField { command, field } => {
                write!(f, "missing field {} in {}", field, command)
            }
            TryFromInteractionError::IncorrectFieldType { command, field, value } => {
                write!(f, "incorrect field type of {} in {}, got {:?}", field, command, value)
            }
            TryFromInteractionError::IncorrectFieldValue { command, field, value } => {
                write!(f, "incorrect field value of {} in {}, got {:?}", field, command, value)
            }
            TryFromInteractionError::UnknownField { command, field } => {
                write!(f, "unknown field {} in {}", field, command)
            }
        }
    }
}

impl Error for TryFromInteractionError {}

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
    TryFromInteraction(TryFromInteractionError),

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
        return Err(HandleApplicationCommandError::from(
            TryFromInteractionError::NoApplicationCommand
        )
        .into());
    };

    Commands::handle_application_command(interaction, *data).await?;
    Ok(())
}

#[derive(Debug, From)]
pub enum UpdateDeferError {
    Http(twilight_http::Error),
    MessageValidation(MessageValidationError),
    EmbedValidation(EmbedValidationError)
}

async fn update_defer_msg(interaction: &Interaction, msg: &str) -> Result<(), UpdateDeferError> {
    STATE
        .discord_client
        .interaction(APPLICATION_ID)
        .update_response(interaction.token.as_str())
        .content(Some(msg))
        .await?;

    Ok(())
}

async fn update_defer_embeds(
    interaction: &Interaction,
    embed_builder: EmbedBuilder
) -> Result<(), UpdateDeferError> {
    STATE
        .discord_client
        .interaction(APPLICATION_ID)
        .update_response(&interaction.token)
        .embeds(Some(&[embed_builder.validate()?.build()]))
        .await?;

    Ok(())
}
