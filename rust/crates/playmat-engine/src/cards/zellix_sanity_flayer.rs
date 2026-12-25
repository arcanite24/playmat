//! Zellix, Sanity Flayer: "Hive Mind: Whenever a player mills one or more creature cards, you create a 1/1 black
//! Horror creature token. {1}, {T}: Target player mills three cards. Choose a Background."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ZellixSanityFlayer.ZellixSanityFlayerTriggeredAbility",
    "new OneOrMoreMilledTriggeredAbility(StaticFilters.FILTER_CARD_CREATURE, new CreateTokenEffect(new Horror2Token()))",
    any_batch,
)];
