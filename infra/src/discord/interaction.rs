use twilight_model::application::interaction::{Interaction, InteractionData, InteractionType};

use super::bot::Bot;

pub mod defer;
pub mod response;

#[tracing::instrument(skip_all, fields(
    interaction_id = %interaction.id,
    guild_id = interaction.guild_id.map(|id| id.get()),
    user_id = interaction.author_id().map(|id| id.get()),
    interaction_kind = ?interaction.kind,
    command_name,
    component_id,
    modal_id
), err(Debug))]
pub async fn handle_interaction<B: Bot + ?Sized>(
    bot: &B,
    interaction: Interaction
) -> Result<(), B::InteractionError> {
    let span = tracing::Span::current();
    match interaction.data.as_ref() {
        Some(InteractionData::ApplicationCommand(data)) => {
            span.record("command_name", data.name.as_str());
        }
        Some(InteractionData::MessageComponent(data)) => {
            span.record("component_id", data.custom_id.as_str());
        }
        Some(InteractionData::ModalSubmit(data)) => {
            span.record("modal_id", data.custom_id.as_str());
        }
        _ => {}
    }

    tracing::debug!("handling interaction");
    match interaction.kind {
        InteractionType::MessageComponent => bot.handle_message_component(interaction).await?,
        InteractionType::ModalSubmit => bot.handle_modal_submit(interaction).await?,
        InteractionType::ApplicationCommand => bot.handle_application_command(interaction).await?,
        InteractionType::ApplicationCommandAutocomplete => {
            bot.handle_application_command_autocomplete(interaction).await?
        }
        _ => ()
    }

    Ok(())
}
