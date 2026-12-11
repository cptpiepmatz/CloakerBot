#![allow(unused)]
#![allow(unstable_name_collisions)]

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use std::{io, iter};

use derive_more::From;
use futures::stream::StreamExt;
use infra::diagnostics::panic::ExpectReport;
use infra::diagnostics::{logging, panic};
use infra::discord::bot::{Bot, forward_handlers};
use infra::state::{State, StateDependencies};
use infra::sync::{KeyLock, VolatileMap};
use infra::util::cache::CacheUpdateEvent;
use interaction::COMMANDS_REGISTER;
use macros::{lazy_env, require, trim};
use miette::IntoDiagnostic;
use songbird::Songbird;
use songbird::shards::TwilightMap;
use takedown::sounds::Sound;
use thiserror::Error;
use tokio::sync::Mutex;
use tokio_stream::wrappers::IntervalStream;
use tracing::Instrument;
use twilight_gateway::error::{ReceiveMessageError, ReceiveMessageErrorType};
use twilight_model::application::interaction::Interaction;
use twilight_model::gateway::Intents;
use twilight_model::gateway::event::Event as DiscordEvent;
use twilight_model::gateway::payload::incoming;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker, UserMarker};
use twilight_model::oauth::scope;

use crate::data::Database;
use crate::discord::emojis;
use crate::interaction::HandleInteractionError;
use crate::takedown::PlannedTakedown;
use crate::takedown::danger_zones::{CheckDangerZonesError, check_danger_zones};
use crate::takedown::random::{CheckRandomError, handle_random_check};

mod assets;
mod data;
mod discord;
mod http_server;
mod interaction;
mod link;
mod owner_notifications;
mod ranks;
mod takedown;

include!(concat!(env!("OUT_DIR"), "/git.rs"));

static_toml::static_toml! {
    static MANIFEST = include_toml!("Cargo.toml");
}

#[rustfmt::skip]
const CLIENT_ID: u64 = macros::env!(
    "DISCORD_CLIENT_ID", 
    dev = 1369284129031458906u64, 
    prod = 772259037580361729u64
);

const APPLICATION_ID: Id<ApplicationMarker> = Id::new(CLIENT_ID);
const BOT_USER_ID: Id<UserMarker> = Id::new(CLIENT_ID);
const INVITE_SCOPES: &[&str] = &[scope::BOT, scope::APPLICATIONS_COMMANDS];

static TOKEN: LazyString = lazy_env!("DISCORD_TOKEN");
const INTENTS: Intents = Intents::GUILDS
    .union(Intents::GUILD_VOICE_STATES)
    .union(Intents::GUILD_MESSAGES)
    .union(Intents::GUILD_INTEGRATIONS);

// "cloak" on a T9 keypad, since "cloaker" exceeds the port range
const HTTP_PORT: u16 = macros::env!("HTTP_PORT", 25625u16);
const HTTP_HOST: &str = macros::env!("HTTP_HOST", "0.0.0.0");
static CLIENT_SECRET: LazyString = lazy_env!("DISCORD_CLIENT_SECRET");
static COOKIE_SECRET: LazyString = lazy_env!("COOKIE_SECRET");
const REDIRECT_URI: &str = macros::env!(
    "DISCORD_REDIRECT_URI",
    dev = "https://dev.cloakerbot.cptpiepmatz.de/callback",
    prod = "https://cloakerbot.cptpiepmatz.de/callback"
);

const RANDOM_CHECK_EVERY: Duration = Duration::from_secs(15);
const BACKUP_INTERVAL: Duration =
    Duration::from_secs(macros::env!("BACKUP_INTERVAL_SECONDS", 300u64));

#[cfg(debug_assertions)]
const DEFAULT_LOG_FILTER: &str =
    const_format::concatcp!(logging::DEFAULT_FILTER, ",CloakerBot=debug,songbird=debug");
#[cfg(not(debug_assertions))]
const DEFAULT_LOG_FILTER: &str =
    const_format::concatcp!(logging::DEFAULT_FILTER, ",CloakerBot=info");

#[derive(Debug)]
struct AppState {
    database: Database,
    /// Lock per guild to allow only one takedown to happen per guild.
    takedown_locks: KeyLock<Id<GuildMarker>>,
    /// Planned takedowns per guild.
    ///
    /// As only one takedown may happen per guild, a single values is fine.
    planned_takedowns: VolatileMap<Id<GuildMarker>, PlannedTakedown>,
    songbird: Songbird,
    owner_notifications: Mutex<HashMap<Id<UserMarker>, data::owner_notifications::OwnerNotified>>,
    linked_role_locks: KeyLock<Id<UserMarker>>
}

static STATE: LazyLock<State<AppState>> = LazyLock::new(|| {
    State::new(
        StateDependencies { discord_token: &TOKEN, discord_intents: INTENTS },
        |mut state| {
            let shard = state.discord_shard.get().expect_report("shard went missing");

            let songbird = Songbird::twilight(
                Arc::new(TwilightMap::new(HashMap::from([(shard.id().number(), shard.sender())]))),
                BOT_USER_ID
            );

            let takedown_locks = Default::default();
            let planned_takedowns = Default::default();

            let database = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(Database::init("data/cloaker.sqlite"))
                    .expect_report("could not init database")
            });

            state.with(AppState {
                database,
                takedown_locks,
                planned_takedowns,
                songbird,
                owner_notifications: Default::default(),
                linked_role_locks: Default::default()
            })
        }
    )
});

#[tokio::main]
async fn main() -> miette::Result<()> {
    panic::init();
    logging::init(DEFAULT_LOG_FILTER).into_diagnostic()?;
    tracing::info!("starting cloakerbot");

    #[allow(deprecated, reason = "post quantum should not be an issue yet")]
    rustls::crypto::ring::default_provider()
        .install_default()
        .map_err(|_| miette::miette!("could not select the TLS crypto provider"))?;

    let state = LazyLock::force(&STATE);

    // prepare backups
    if !(Duration::from_secs(1)..=Duration::from_secs(86400)).contains(&BACKUP_INTERVAL) {
        return Err(miette::miette!("BACKUP_INTERVAL_SECONDS must be between 1 and 86400"));
    }
    let backups = tokio::spawn(state.database.maintain_backups(BACKUP_INTERVAL).instrument(
        tracing::info_span!("database_backups", interval_seconds = BACKUP_INTERVAL.as_secs())
    ));

    let shard = state.discord_shard.eject().expect_report("shard went missing");

    // ensure that technically lazy elements are evaluated
    tracing::debug!("loading bundled sounds");
    Sound::load_eagerly();
    tracing::info!("bundled sounds loaded");
    tracing::debug!("registering application commands");
    LazyLock::force(&COMMANDS_REGISTER);
    tracing::info!("application commands registered");
    LazyLock::force(&emojis::EMOJIS_REGISTER);
    tracing::debug!("registering linked-role metadata");
    link::application_role_connection::register_metadata()
        .await
        .map_err(|error| miette::miette!("registering linked-role metadata failed: {error:?}"))?;
    tracing::info!("linked-role metadata registered");

    // spawn server for account linking
    let http_server =
        tokio::spawn(http_server::serve().instrument(tracing::info_span!("http_server")));
    let linked_roles = tokio::spawn(
        link::application_role_connection::maintain_connections()
            .instrument(tracing::info_span!("linked_role_maintenance"))
    );

    let random_check_interval = IntervalStream::new(tokio::time::interval(RANDOM_CHECK_EVERY))
        .map(|_| CloakerEvent::RandomCheck);

    let event_handler = tokio::spawn(infra::discord::bot::run(
        &CloakerBot,
        shard,
        &state.discord_cache,
        random_check_interval
    ));

    tokio::select! {
        server = http_server => server.into_diagnostic()?.into_diagnostic()?,
        handler = event_handler => handler.into_diagnostic()?,
        roles = linked_roles => roles.into_diagnostic()?,
        backup = backups => backup.into_diagnostic()?
    }

    Err(miette::miette!("a bot worker stopped unexpectedly"))
}

struct CloakerBot;

type BotEvent = infra::discord::bot::Event<CloakerEvent>;

#[derive(Debug)]
enum CloakerEvent {
    RandomCheck
}

#[derive(Debug, Error, From)]
enum HandleEventError {
    #[error("gateway requires reconnection")]
    Fatal,

    #[error("Discord event failed: {0:?}")]
    Discord(HandleDiscordEventError),

    #[error("danger-zone check failed: {0:?}")]
    CheckDangerZones(CheckDangerZonesError),

    #[error("random-takedown check failed: {0:?}")]
    RandomCheck(CheckRandomError)
}

impl HandleEventError {
    fn check_fatal(source: ReceiveMessageError) -> Result<(), Self> {
        type E = ReceiveMessageErrorType;
        match source.kind() {
            E::Reconnect => Err(HandleEventError::Fatal),
            _ => Ok(())
        }
    }
}

impl Bot for CloakerBot {
    type DiscordEventError = HandleDiscordEventError;
    type Event = CloakerEvent;
    type InteractionError = HandleInteractionError;

    forward_handlers! {
        async fn handle_application_command(interaction: Interaction)
            -> Self::InteractionError
            => interaction::handle_application_command(interaction).await?;

        async fn handle_application_command_autocomplete(interaction: Interaction)
            -> Self::InteractionError
            => interaction::handle_application_command_autocomplete(interaction).await?;

        async fn handle_message_component(interaction: Interaction)
            -> Self::InteractionError
            => interaction::handle_message_component(interaction).await?;

        async fn handle_modal_submit(interaction: Interaction)
            -> Self::InteractionError
            => interaction::handle_modal_submit(interaction).await?;

        async fn handle_message_create(event: incoming::MessageCreate)
            -> Self::DiscordEventError
            => owner_notifications::on_message(&event).await?;

        async fn handle_interaction_create(&self, event: incoming::InteractionCreate)
            -> Self::DiscordEventError
            => self.handle_interaction(event.0).await?;

        async fn before_discord_event(event: &DiscordEvent)
            -> Self::DiscordEventError
            => STATE.songbird.process(event).await;
    }

    fn event_name(event: &CloakerEvent) -> &'static str {
        match event {
            CloakerEvent::RandomCheck => "random_check"
        }
    }

    async fn ready(&self) {
        tracing::info!("bot is ready");
    }

    async fn handle_event(&self, event: BotEvent) {
        async fn run(bot: &CloakerBot, event: BotEvent) -> Result<(), HandleEventError> {
            match event {
                BotEvent::Discord(event) => match event {
                    Ok(event) => bot.handle_discord_event(*event).await?,
                    Err(source) => HandleEventError::check_fatal(source)?
                },
                BotEvent::Custom(CloakerEvent::RandomCheck) => handle_random_check().await?,
                BotEvent::CacheUpdate(update) => match update {
                    CacheUpdateEvent::VoiceChannelUpdate(update) => {
                        check_danger_zones(update).await?
                    }
                }
            }

            Ok(())
        }

        if let Err(error) = run(self, event).await &&
            !matches!(error, HandleEventError::Discord(HandleDiscordEventError::Interaction(_)))
        {
            tracing::error!(?error, "event handling failed");
        }
    }

    async fn handle_guild_delete(
        &self,
        deleted: incoming::GuildDelete
    ) -> Result<(), HandleDiscordEventError> {
        require!(deleted.unavailable != Some(true) else Ok(()));
        let _lock = STATE.takedown_locks.lock(deleted.id).await;
        STATE.database.remove_guild(deleted.id).await?;
        tracing::info!(guild_id = %deleted.id, "removed persistent data for departed guild");
        STATE.owner_notifications.lock().await.clear();
        Ok(())
    }
}

#[derive(Debug, From)]
enum HandleDiscordEventError {
    Database(sqlx::Error),
    Interaction(HandleInteractionError),
    OwnerNotification(owner_notifications::OwnerNotificationError)
}

type LazyString = LazyLock<String>;
