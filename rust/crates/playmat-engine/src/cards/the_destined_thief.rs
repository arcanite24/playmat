//! The Destined Thief: "The Destined Thief can't be blocked. {U}, {T}: Another target creature you control can't be
//! blocked this turn. Whenever one or more creatures you control deal combat damage to one or more players, draw a card,
//! then discard a card. If you have a full party, instead draw three cards."

use super::*;

/// The base `OneOrMoreCombatDamagePlayerTriggeredAbility` checks combat damage from creatures you control; this
/// handler matches Java's batch check in two-player play (note: `DamagePlayerBatch` fires per damaged player).
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheDestinedThief.TheDestinedThiefTriggeredAbility",
    r#"new OneOrMoreCombatDamagePlayerTriggeredAbility(new ConditionalOneShotEffect(new DrawCardSourceControllerEffect(3), new DrawDiscardControllerEffect(1, 1), FullPartyCondition.instance, "draw a card, then discard a card. If you have a full party, instead draw three cards"), StaticFilters.FILTER_CONTROLLED_CREATURES)"#,
    any_batch,
)];
