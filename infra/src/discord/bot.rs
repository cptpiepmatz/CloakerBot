use futures::stream::{self, Stream, StreamExt, select};
use tracing::Instrument;
use twilight_gateway::error::ReceiveMessageError;
use twilight_gateway::{EventTypeFlags, Shard, StreamExt as TwilightStreamExt};
use twilight_model::gateway::event::Event as DiscordEvent;

use crate::util::cache::{CacheUpdateEvent, ObservableCache};

#[derive(Debug)]
pub enum Event<E> {
    Discord(Result<Box<DiscordEvent>, ReceiveMessageError>),
    CacheUpdate(CacheUpdateEvent),
    Custom(E)
}

pub trait Bot: Send + Sync + 'static {
    type Event: Send + 'static;

    /// Returns a short snake_case name for tracing, such as `random_check`.
    fn event_name(event: &Self::Event) -> &'static str;

    fn ready(&self) -> impl Future<Output = ()> + Send;

    fn handle_event(&self, event: Event<Self::Event>) -> impl Future<Output = ()> + Send;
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
