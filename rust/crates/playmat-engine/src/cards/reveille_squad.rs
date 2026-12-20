//! Reveille Squad: "Whenever one or more creatures attack you, if Reveille Squad is untapped, you may untap all
//! creatures you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ReveilleSquad.ReveilleSquadTriggeredAbility",
    "new AttacksYouTriggeredAbility(new UntapAllControllerEffect(StaticFilters.FILTER_CONTROLLED_CREATURE), true)",
    source_untapped,
)];

/// Intervening "if": `SourceTappedCondition.UNTAPPED`, checked both on trigger and on resolution.
fn source_untapped(game: &Game, t: &StackItem) -> bool {
    let o = game.obj(t.card);
    o.zone == Zone::Battlefield && !o.tapped && t.ability.is_none_or(|(_, zcc)| o.zcc == zcc)
}
