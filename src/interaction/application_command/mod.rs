use std::collections::HashMap;
use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::sync::LazyLock;

use derive_more::From;
use infra::diagnostics::panic::ExpectReport;
use infra::discord::command::Command as BotCommand;
use twilight_http::client::InteractionClient;
use twilight_http::error::Error as TwilightHttpError;
use twilight_http::response::DeserializeBodyError;
use twilight_model::application::command::{Command, CommandType};
use twilight_model::application::interaction::application_command::{
    CommandData, CommandOptionValue
};
use twilight_model::application::interaction::{Interaction, InteractionData};
use twilight_model::id::Id;
use twilight_model::id::marker::CommandMarker;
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
    UnknownCommandName { name: String },
    MissingField { command: String, field: String },
    IncorrectFieldType { command: String, field: String, value: CommandOptionValue },
    IncorrectFieldValue { command: String, field: String, value: CommandOptionValue },
    UnknownField { command: String, field: String }
}

impl Display for TryFromInteractionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            TryFromInteractionError::NoApplicationCommand => write!(f, "no application command"),
            TryFromInteractionError::UnknownCommandName { name } => {
                write!(f, "unknown command {}", name)
            }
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

pub struct CommandsRegister {
    config: Id<CommandMarker>,
    cloaker: Id<CommandMarker>,
    counter: Id<CommandMarker>,
    help: Id<CommandMarker>,
    ranks: Id<CommandMarker>
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterCommandsError {
    #[error("could not register commands with Discord")]
    Http(#[from] TwilightHttpError),

    #[error("could not decode registered commands")]
    DeserializeBody(#[from] DeserializeBodyError),

    #[error("Discord returned an unknown command registration: {0:?}")]
    UnknownCommand(Command),

    #[error("Discord did not return all required command registrations: {0:?}")]
    MissingRegistries(Vec<Command>)
}

pub static COMMANDS_REGISTER: LazyLock<CommandsRegister> = LazyLock::new(|| {
    let client = STATE.discord_client.interaction(APPLICATION_ID);

    let commands = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current()
            .block_on(async {
                Result::<_, RegisterCommandsError>::Ok(
                    client
                        .set_global_commands(&[
                            CloakerCommand::build_twilight_command(),
                            CloakerUserCommand::build_twilight_command(),
                            CloakerMessageCommand::build_twilight_command(),
                            CounterCommand::build_twilight_command(),
                            CounterUserCommand::build_twilight_command(),
                            CounterMessageCommand::build_twilight_command(),
                            ConfigCommand::build_twilight_command(),
                            RanksCommand::build_twilight_command(),
                            HelpCommand::build_twilight_command()
                        ])
                        .await?
                        .models()
                        .await?
                )
            })
            .expect_report("could not register commands")
    });

    let mut command_map = HashMap::new();
    for command in commands.iter() {
        // we only care for chat input IDs
        if command.kind != CommandType::ChatInput {
            continue;
        }

        let mapped_command =
            command_map.entry(command.name.as_str()).or_insert_with(|| command.clone());
        if mapped_command.version.into_nonzero() < command.version.into_nonzero() {
            command_map.insert(command.name.as_str(), command.clone());
        }
    }

    let mut config: Option<Id<CommandMarker>> = None;
    let mut cloaker: Option<Id<CommandMarker>> = None;
    let mut counter: Option<Id<CommandMarker>> = None;
    let mut help: Option<Id<CommandMarker>> = None;
    let mut ranks: Option<Id<CommandMarker>> = None;

    for (command_name, command) in command_map {
        if command.guild_id.is_some() {
            continue;
        }

        match (command_name, command.id) {
            (ConfigCommand::NAME, id @ Some(_)) => config = id,
            (CloakerCommand::NAME, id @ Some(_)) => cloaker = id,
            (CounterCommand::NAME, id @ Some(_)) => counter = id,
            (HelpCommand::NAME, id @ Some(_)) => help = id,
            (RanksCommand::NAME, id @ Some(_)) => ranks = id,
            _ => {}
        }
    }

    let (Some(config), Some(cloaker), Some(counter), Some(help), Some(ranks)) =
        (config, cloaker, counter, help, ranks)
    else {
        return Result::<CommandsRegister, _>::Err(RegisterCommandsError::MissingRegistries(
            commands
        ))
        .expect_report("could not init command registry");
    };

    CommandsRegister { config, cloaker, counter, help, ranks }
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
) -> Result<(), HandleApplicationCommandError> {
    let Some(InteractionData::ApplicationCommand(data)) = interaction.data.take()
    else {
        return Err(TryFromInteractionError::NoApplicationCommand.into());
    };

    match (data.name.as_str(), data.kind) {
        (CloakerUserCommand::NAME, CommandType::User) => {
            run_command::<CloakerUserCommand>(interaction, *data).await
        }
        (CloakerMessageCommand::NAME, CommandType::Message) => {
            run_command::<CloakerMessageCommand>(interaction, *data).await
        }
        (CounterUserCommand::NAME, CommandType::User) => {
            run_command::<CounterUserCommand>(interaction, *data).await
        }
        (CounterMessageCommand::NAME, CommandType::Message) => {
            run_command::<CounterMessageCommand>(interaction, *data).await
        }
        (CloakerCommand::NAME, CommandType::ChatInput) => {
            run_command::<CloakerCommand>(interaction, *data).await
        }
        (ConfigCommand::NAME, CommandType::ChatInput) => {
            run_command::<ConfigCommand>(interaction, *data).await
        }
        (CounterCommand::NAME, CommandType::ChatInput) => {
            run_command::<CounterCommand>(interaction, *data).await
        }
        (HelpCommand::NAME, CommandType::ChatInput) => {
            run_command::<HelpCommand>(interaction, *data).await
        }
        (RanksCommand::NAME, CommandType::ChatInput) => {
            run_command::<RanksCommand>(interaction, *data).await
        }
        _ => Err(TryFromInteractionError::UnknownCommandName { name: data.name }.into())
    }
}

async fn run_command<C>(
    interaction: Interaction,
    data: CommandData
) -> Result<(), HandleApplicationCommandError>
where
    C: BotCommand<
            ParseError = TryFromInteractionError,
            ActionError = HandleApplicationCommandError
        >
{
    let data = C::parse_data(data)?;
    data.action(interaction).await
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

mod derived {
    use super::*;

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

    static COMMANDS_REGISTER: LazyLock<CommandsRegister> = LazyLock::new(|| {
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current()
                .block_on(CommandsRegister::register(
                    STATE.discord_client.interaction(APPLICATION_ID)
                ))
                .expect_report("could not register commands")
        })
    });
}
