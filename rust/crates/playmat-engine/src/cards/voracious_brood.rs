//! Voracious Brood: "This creature enters with a +1/+1 counter on it for each creature card in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VoraciousBrood.VoraciousBroodEffect", apply),
    Handler::trigger(
        "VoraciousBrood.VoraciousBroodAbility",
        "new ZoneChangeBatchTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance(), GetXValue.instance), null, Zone.GRAVEYARD, StaticFilters.FILTER_CARD_CREATURE, TargetController.YOU, true)",
        any_batch,
    ),
];

/// Enters with a +1/+1 counter for each creature card in the controller's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Creature))
        .count() as i32;
    if amount > 0 {
        add_entering_counters_by(game, cx.source_id(), "+1/+1", amount, Some(you));
    }
    Some(())
}
