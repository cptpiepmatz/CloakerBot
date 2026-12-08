use twilight_model::application::interaction::application_command::{
    CommandData, CommandDataOption, CommandOptionValue
};

#[derive(Debug, thiserror::Error)]
pub enum CommandParseError {
    #[error("missing field {field} in {command}")]
    MissingField { command: String, field: String },

    #[error("incorrect field type of {field} in {command}, got {value:?}")]
    IncorrectFieldType { command: String, field: String, value: CommandOptionValue },

    #[error("incorrect field value of {field} in {command}, got {value:?}")]
    IncorrectFieldValue { command: String, field: String, value: CommandOptionValue },

    #[error("unknown field {field} in {command}")]
    UnknownField { command: String, field: String }
}

pub fn extract_subcommand<'a>(
    data: &'a CommandData,
    command_name: &str
) -> Result<(String, &'a [CommandDataOption]), CommandParseError> {
    let Some(CommandDataOption { name, value }) = data.options.first()
    else {
        return Err(CommandParseError::MissingField {
            command: command_name.into(),
            field: "subcommand".into()
        });
    };

    let CommandOptionValue::SubCommand(options) = value
    else {
        return Err(CommandParseError::IncorrectFieldType {
            command: command_name.into(),
            field: "subcommand".into(),
            value: value.clone()
        });
    };

    Ok((name.clone(), options))
}
