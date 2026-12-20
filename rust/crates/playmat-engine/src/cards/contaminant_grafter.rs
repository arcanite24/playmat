//! Contaminant Grafter: "Trample. Toxic 1. Whenever one or more creatures you control deal combat damage to one or more
//! players, proliferate. Corrupted: At the beginning of your end step, if an opponent has three or more poison counters,
//! draw a card, then you may put a land card from your hand onto the battlefield."

use super::*;

/// The base `OneOrMoreCombatDamagePlayerTriggeredAbility` checks combat damage from creatures you control; this
/// handler matches Java's batch check in two-player play (note: `DamagePlayerBatch` fires per damaged player).
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ContaminantGrafter.ContaminantGrafterTriggeredAbility",
    "new OneOrMoreCombatDamagePlayerTriggeredAbility(new ProliferateEffect(false), StaticFilters.FILTER_CONTROLLED_CREATURES)",
    any_batch,
)];
