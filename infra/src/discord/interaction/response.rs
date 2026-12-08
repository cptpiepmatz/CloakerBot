use twilight_http::client::InteractionClient;
use twilight_model::application::interaction::Interaction;
use twilight_util::builder::embed::EmbedBuilder;
use twilight_validate::embed::EmbedValidationError;
use twilight_validate::message::MessageValidationError;

#[derive(Debug, thiserror::Error)]
pub enum UpdateDeferError {
    #[error("could not update deferred interaction")]
    Http(#[from] twilight_http::Error),

    #[error("invalid deferred response message")]
    MessageValidation(#[from] MessageValidationError),

    #[error("invalid deferred response embed")]
    EmbedValidation(#[from] EmbedValidationError)
}

pub async fn update_defer_msg(
    client: InteractionClient<'_>,
    interaction: &Interaction,
    message: &str
) -> Result<(), UpdateDeferError> {
    client.update_response(&interaction.token).content(Some(message)).await?;
    Ok(())
}

pub async fn update_defer_embeds(
    client: InteractionClient<'_>,
    interaction: &Interaction,
    embed: EmbedBuilder
) -> Result<(), UpdateDeferError> {
    client.update_response(&interaction.token).embeds(Some(&[embed.validate()?.build()])).await?;
    Ok(())
}
