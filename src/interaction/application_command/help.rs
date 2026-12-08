use std::fmt::Write;
use std::ops::Deref;
use std::sync::LazyLock;

use infra::discord::command::Command;
use twilight_mention::Mention;
use twilight_mention::fmt::{CommandMention, MentionFormat};
use twilight_model::application::command::CommandOption;
use twilight_model::application::interaction::application_command::{
    CommandData, CommandOptionValue
};
use twilight_model::application::interaction::{Interaction, InteractionContextType};
use twilight_model::channel::message::MessageFlags;
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};
use twilight_model::id::Id;
use twilight_model::id::marker::CommandMarker;
use twilight_util::builder::InteractionResponseDataBuilder;
use twilight_util::builder::command::StringBuilder;

use super::COMMANDS_REGISTER;
use crate::assets::{COLORS, templates};
use crate::interaction::application_command::{
    HandleApplicationCommandError, TryFromInteractionError, cloaker, config, counter, ranks
};
use crate::{APPLICATION_ID, BOT_USER_ID, STATE, assets};

pub static TOPICS: &[&str] = &[
    "takedowns",
    "config",
    "danger zones",
    "immunity",
    "log channel",
    "random takedowns",
    "countering",
    "ranks"
];
pub static ID: LazyLock<Id<CommandMarker>> = LazyLock::new(|| COMMANDS_REGISTER.help.id);
pub static MENTION: LazyLock<MentionFormat<CommandMention>> =
    macros::command_mention![command HelpCommand];

pub enum HelpCommand {
    All,
    Takedowns,
    Config,
    DangerZones,
    Immunity,
    LogChannel,
    RandomTakedowns,
    Countering,
    Ranks
}

impl Command for HelpCommand {
    type ActionError = HandleApplicationCommandError;
    type ParseError = TryFromInteractionError;

    const DESCRIPTION: &str = "Explains CloakerBot features and configuration by topic.";
    const NAME: &str = "help";

    fn contexts() -> Option<Vec<InteractionContextType>> {
        Some(vec![InteractionContextType::Guild])
    }

    fn options() -> Vec<CommandOption> {
        vec![
            StringBuilder::new("topic", "The topic you want help with.")
                .choices(TOPICS.iter().map(|topic| ((*topic).to_owned(), (*topic).to_owned())))
                .build(),
        ]
    }

    fn parse_data(value: CommandData) -> Result<Self, Self::ParseError> {
        let Some(data) = value.options.into_iter().next()
        else {
            return Ok(Self::All);
        };

        let CommandOptionValue::String(selected) = &data.value
        else {
            return Err(TryFromInteractionError::IncorrectFieldType {
                command: Self::NAME.to_owned(),
                field: String::from("topic"),
                value: data.value
            });
        };

        match selected.as_str() {
            "takedowns" => Ok(Self::Takedowns),
            "config" => Ok(Self::Config),
            "danger zones" => Ok(Self::DangerZones),
            "immunity" => Ok(Self::Immunity),
            "log channel" => Ok(Self::LogChannel),
            "random takedowns" => Ok(Self::RandomTakedowns),
            "countering" => Ok(Self::Countering),
            "ranks" => Ok(Self::Ranks),
            _ => Err(TryFromInteractionError::IncorrectFieldValue {
                command: Self::NAME.to_owned(),
                field: String::from("topic"),
                value: data.value
            })
        }
    }

    async fn action(self, interaction: Interaction) -> Result<(), HandleApplicationCommandError> {
        let mut content = String::new();
        let help_title = templates::help::title();

        // writing to String is infallible anyways
        #[allow(unused_must_use)]
        {
            match self {
                HelpCommand::All => {
                    write!(content, "{}", templates::help::overview());
                    content.write_char('\n');
                    writeln!(content, "{}", cloaker::MENTION.deref());
                    writeln!(content, "{}", cloaker::CloakerCommand::DESCRIPTION);
                    content.write_char('\n');
                    writeln!(content, "{}", config::MENTION.deref());
                    writeln!(content, "{}", config::ConfigCommand::DESCRIPTION);
                    content.write_char('\n');
                    writeln!(content, "{}", counter::MENTION.deref());
                    writeln!(content, "{}", counter::CounterCommand::DESCRIPTION);
                    content.write_char('\n');
                    writeln!(content, "{}", MENTION.deref());
                    writeln!(content, "{}", Self::DESCRIPTION);
                    content.write_char('\n');
                    writeln!(content, "{}", ranks::MENTION.deref());
                    writeln!(content, "{}", ranks::RanksCommand::DESCRIPTION);
                }
                HelpCommand::Takedowns => {
                    writeln!(content, "{}Takedowns", help_title);
                    write!(
                        content,
                        "{}",
                        assets::help_texts::takedowns(
                            BOT_USER_ID.mention(),
                            cloaker::MENTION.deref(),
                            counter::MENTION.deref()
                        )
                    );
                }
                HelpCommand::Config => {
                    writeln!(content, "{}Config", help_title);
                    write!(content, "{}", assets::help_texts::config(config::MENTION.deref()));
                }
                HelpCommand::DangerZones => {
                    writeln!(content, "{}Danger zones", help_title);
                    write!(
                        content,
                        "{}",
                        assets::help_texts::danger_zones(
                            BOT_USER_ID.mention(),
                            counter::MENTION.deref()
                        )
                    );
                }
                HelpCommand::Immunity => {
                    writeln!(content, "{}Immunity", help_title);
                    write!(content, "{}", assets::help_texts::immunity(BOT_USER_ID.mention()));
                }
                HelpCommand::LogChannel => {
                    writeln!(content, "{}Log channel", help_title);
                    write!(content, "{}", assets::help_texts::log_channel());
                }
                HelpCommand::RandomTakedowns => {
                    writeln!(content, "{}Random takedowns", help_title);
                    write!(
                        content,
                        "{}",
                        assets::help_texts::random_takedowns(BOT_USER_ID.mention())
                    );
                }
                HelpCommand::Countering => {
                    writeln!(content, "{}Countering", help_title);
                    write!(
                        content,
                        "{}",
                        assets::help_texts::countering(
                            BOT_USER_ID.mention(),
                            counter::MENTION.deref()
                        )
                    );
                }
                HelpCommand::Ranks => {
                    writeln!(content, "{}Ranks", help_title);
                    write!(
                        content,
                        "{}",
                        assets::help_texts::ranks(BOT_USER_ID.mention(), ranks::MENTION.deref())
                    );
                }
            }

            content.write_char('\n');
            content.write_char('\n');
            write!(content, "{}", templates::help::support());
        }

        let response = InteractionResponse {
            kind: InteractionResponseType::ChannelMessageWithSource,
            data: InteractionResponseDataBuilder::new()
                .content(content)
                .flags(MessageFlags::EPHEMERAL)
                .build()
                .into()
        };
        STATE
            .discord_client
            .interaction(APPLICATION_ID)
            .create_response(interaction.id, interaction.token.as_str(), &response)
            .await?;

        Ok(())
    }
}
