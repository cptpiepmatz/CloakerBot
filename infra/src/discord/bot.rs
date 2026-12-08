use futures::stream::{self, Stream, StreamExt, select};
pub use macros::forward_bot_event_handlers as forward_handlers;
use tracing::Instrument;
use twilight_gateway::error::ReceiveMessageError;
use twilight_gateway::{EventTypeFlags, Shard, StreamExt as TwilightStreamExt};
use twilight_model::application::interaction::Interaction;
use twilight_model::gateway::CloseFrame;
use twilight_model::gateway::event::Event as DiscordEvent;
use twilight_model::gateway::payload::incoming;

use crate::util::cache::{CacheUpdateEvent, ObservableCache};

macro_rules! discord_event_handlers {
    (@type GatewayClose) => { Option<CloseFrame<'static>> };
    (@type GatewayHello) => { incoming::Hello };
    (@type GatewayInvalidateSession) => { bool };
    (@type $variant:ident) => { incoming::$variant };

    (@pattern $variant:ident(*$event:ident)) => {
        DiscordEvent::$variant($event)
    };
    (@pattern $variant:ident($event:ident)) => {
        DiscordEvent::$variant($event)
    };
    (@pattern $variant:ident()) => {
        DiscordEvent::$variant
    };

    (@handler $variant:ident => $handler:ident(*$event:ident)) => {
        discord_event_handlers!(@handler $variant => $handler($event));
    };
    (@handler $variant:ident => $handler:ident($event:ident)) => {
        fn $handler(
            &self,
            $event: discord_event_handlers!(@type $variant)
        ) -> impl Future<Output = Result<(), Self::DiscordEventError>> + Send {
            let _ = $event;
            async { Ok(()) }
        }
    };
    (@handler $variant:ident => $handler:ident()) => {
        fn $handler(&self) -> impl Future<Output = Result<(), Self::DiscordEventError>> + Send {
            async { Ok(()) }
        }
    };

    ($($variant:ident => $handler:ident($($argument:tt)*)),* $(,)?) => {
        fn handle_discord_event(
            &self,
            event: DiscordEvent
        ) -> impl Future<Output = Result<(), Self::DiscordEventError>> + Send {
            async move {
                self.before_discord_event(&event).await?;
                match event {
                    $(discord_event_handlers!(@pattern $variant($($argument)*)) => {
                        self.$handler($($argument)*).await
                    },)*
                }
            }
        }

        $(discord_event_handlers!(@handler $variant => $handler($($argument)*));)*
    };
}

#[derive(Debug)]
pub enum Event<E> {
    Discord(Result<Box<DiscordEvent>, ReceiveMessageError>),
    CacheUpdate(CacheUpdateEvent),
    Custom(E)
}

pub trait Bot: Send + Sync + 'static {
    type Event: Send + 'static;
    type DiscordEventError: std::fmt::Debug + Send;
    type InteractionError: std::fmt::Debug + Send;

    /// Returns a short snake_case name for tracing, such as `random_check`.
    fn event_name(event: &Self::Event) -> &'static str;

    fn ready(&self) -> impl Future<Output = ()> + Send;

    fn handle_event(&self, event: Event<Self::Event>) -> impl Future<Output = ()> + Send;

    fn handle_interaction(
        &self,
        interaction: Interaction
    ) -> impl Future<Output = Result<(), Self::InteractionError>> + Send {
        super::interaction::handle_interaction(self, interaction)
    }

    fn handle_application_command(
        &self,
        interaction: Interaction
    ) -> impl Future<Output = Result<(), Self::InteractionError>> + Send {
        let _ = interaction;
        async { Ok(()) }
    }

    fn handle_application_command_autocomplete(
        &self,
        interaction: Interaction
    ) -> impl Future<Output = Result<(), Self::InteractionError>> + Send {
        let _ = interaction;
        async { Ok(()) }
    }

    fn handle_message_component(
        &self,
        interaction: Interaction
    ) -> impl Future<Output = Result<(), Self::InteractionError>> + Send {
        let _ = interaction;
        async { Ok(()) }
    }

    fn handle_modal_submit(
        &self,
        interaction: Interaction
    ) -> impl Future<Output = Result<(), Self::InteractionError>> + Send {
        let _ = interaction;
        async { Ok(()) }
    }

    /// Runs before dispatching a Discord event to its specific handler.
    fn before_discord_event(
        &self,
        event: &DiscordEvent
    ) -> impl Future<Output = Result<(), Self::DiscordEventError>> + Send {
        let _ = event;
        async { Ok(()) }
    }

    discord_event_handlers! {
        AutoModerationActionExecution => handle_auto_moderation_action_execution(event),
        AutoModerationRuleCreate => handle_auto_moderation_rule_create(event),
        AutoModerationRuleDelete => handle_auto_moderation_rule_delete(event),
        AutoModerationRuleUpdate => handle_auto_moderation_rule_update(event),
        BanAdd => handle_ban_add(event),
        BanRemove => handle_ban_remove(event),
        ChannelCreate => handle_channel_create(*event),
        ChannelDelete => handle_channel_delete(*event),
        ChannelPinsUpdate => handle_channel_pins_update(event),
        ChannelUpdate => handle_channel_update(*event),
        CommandPermissionsUpdate => handle_command_permissions_update(event),
        EntitlementCreate => handle_entitlement_create(event),
        EntitlementDelete => handle_entitlement_delete(event),
        EntitlementUpdate => handle_entitlement_update(event),
        GatewayClose => handle_gateway_close(event),
        GatewayHeartbeat => handle_gateway_heartbeat(),
        GatewayHeartbeatAck => handle_gateway_heartbeat_ack(),
        GatewayHello => handle_gateway_hello(event),
        GatewayInvalidateSession => handle_gateway_invalidate_session(resumable),
        GatewayReconnect => handle_gateway_reconnect(),
        GuildAuditLogEntryCreate => handle_guild_audit_log_entry_create(*event),
        GuildCreate => handle_guild_create(*event),
        GuildDelete => handle_guild_delete(event),
        GuildEmojisUpdate => handle_guild_emojis_update(event),
        GuildIntegrationsUpdate => handle_guild_integrations_update(event),
        GuildScheduledEventCreate => handle_guild_scheduled_event_create(*event),
        GuildScheduledEventDelete => handle_guild_scheduled_event_delete(*event),
        GuildScheduledEventUpdate => handle_guild_scheduled_event_update(*event),
        GuildScheduledEventUserAdd => handle_guild_scheduled_event_user_add(event),
        GuildScheduledEventUserRemove => handle_guild_scheduled_event_user_remove(event),
        GuildStickersUpdate => handle_guild_stickers_update(event),
        GuildUpdate => handle_guild_update(*event),
        IntegrationCreate => handle_integration_create(*event),
        IntegrationDelete => handle_integration_delete(event),
        IntegrationUpdate => handle_integration_update(*event),
        InteractionCreate => handle_interaction_create(*event),
        InviteCreate => handle_invite_create(*event),
        InviteDelete => handle_invite_delete(event),
        MemberAdd => handle_member_add(*event),
        MemberRemove => handle_member_remove(event),
        MemberUpdate => handle_member_update(*event),
        MemberChunk => handle_member_chunk(event),
        MessageCreate => handle_message_create(*event),
        MessageDelete => handle_message_delete(event),
        MessageDeleteBulk => handle_message_delete_bulk(event),
        MessagePollVoteAdd => handle_message_poll_vote_add(event),
        MessagePollVoteRemove => handle_message_poll_vote_remove(event),
        MessageUpdate => handle_message_update(*event),
        PresenceUpdate => handle_presence_update(*event),
        RateLimited => handle_rate_limited(event),
        ReactionAdd => handle_reaction_add(*event),
        ReactionRemove => handle_reaction_remove(*event),
        ReactionRemoveAll => handle_reaction_remove_all(event),
        ReactionRemoveEmoji => handle_reaction_remove_emoji(event),
        Ready => handle_ready(event),
        Resumed => handle_resumed(),
        RoleCreate => handle_role_create(event),
        RoleDelete => handle_role_delete(event),
        RoleUpdate => handle_role_update(event),
        StageInstanceCreate => handle_stage_instance_create(event),
        StageInstanceDelete => handle_stage_instance_delete(event),
        StageInstanceUpdate => handle_stage_instance_update(event),
        ThreadCreate => handle_thread_create(*event),
        ThreadDelete => handle_thread_delete(event),
        ThreadListSync => handle_thread_list_sync(event),
        ThreadMemberUpdate => handle_thread_member_update(*event),
        ThreadMembersUpdate => handle_thread_members_update(event),
        ThreadUpdate => handle_thread_update(*event),
        TypingStart => handle_typing_start(*event),
        UnavailableGuild => handle_unavailable_guild(event),
        UserUpdate => handle_user_update(event),
        VoiceServerUpdate => handle_voice_server_update(event),
        VoiceStateUpdate => handle_voice_state_update(*event),
        WebhooksUpdate => handle_webhooks_update(event),
    }
}

async fn dispatch<B: Bot>(bot: &B, event: Event<B::Event>) {
    let event_name = match &event {
        Event::Discord(Ok(event)) => event.kind().name().unwrap_or("unknown"),
        Event::Discord(Err(_)) => "gateway_error",
        Event::CacheUpdate(_) => "cache_update",
        Event::Custom(event) => B::event_name(event)
    };
    let span = tracing::info_span!("handle_event", event_kind = event_name);
    bot.handle_event(event).instrument(span).await;
}

pub async fn run<B: Bot>(
    bot: &'static B,
    shard: Shard,
    cache: &ObservableCache,
    custom_events: impl Stream<Item = B::Event>
) {
    let discord_events = stream::unfold(shard, |mut shard| async {
        shard
            .next_event(EventTypeFlags::all())
            .await
            .map(|event| (Event::Discord(event.map(Box::new)), shard))
    });
    let events = select(discord_events, custom_events.map(Event::Custom));
    futures::pin_mut!(events);

    loop {
        match events.next().await {
            None => return,
            Some(event @ Event::Discord(Err(_))) => dispatch(bot, event).await,
            Some(Event::Discord(Ok(event))) if matches!(*event, DiscordEvent::Ready(_)) => {
                cache.observe(&event);
                dispatch(bot, Event::Discord(Ok(event))).await;
                break;
            }
            _ => continue
        }
    }

    bot.ready().await;
    while let Some(event) = events.next().await {
        if let Event::Discord(Ok(discord_event)) = &event &&
            let Some(update) = cache.observe(discord_event)
        {
            tokio::spawn(dispatch(bot, Event::CacheUpdate(update)).in_current_span());
        }

        tokio::spawn(dispatch(bot, event).in_current_span());
    }
}
