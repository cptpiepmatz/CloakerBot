use twilight_http::client::InteractionClient;
use twilight_model::application::interaction::Interaction;
use twilight_model::channel::message::MessageFlags;
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType
};
use twilight_util::builder::InteractionResponseDataBuilder;

#[derive(Debug, thiserror::Error)]
#[error("could not defer interaction")]
pub struct DeferError(#[from] twilight_http::Error);

pub async fn public(
    client: InteractionClient<'_>,
    interaction: &Interaction
) -> Result<(), DeferError> {
    respond(client, interaction, None).await
}

pub async fn ephemeral(
    client: InteractionClient<'_>,
    interaction: &Interaction
) -> Result<(), DeferError> {
    let data = InteractionResponseDataBuilder::new().flags(MessageFlags::EPHEMERAL).build();
    respond(client, interaction, Some(data)).await
}

async fn respond(
    client: InteractionClient<'_>,
    interaction: &Interaction,
    data: Option<InteractionResponseData>
) -> Result<(), DeferError> {
    let response = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data
    };
    client.create_response(interaction.id, &interaction.token, &response).await?;
    Ok(())
}
