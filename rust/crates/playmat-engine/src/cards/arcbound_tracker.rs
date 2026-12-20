//! Arcbound Tracker: "Menace. Whenever you cast a spell other than your first spell each turn, put a +1/+1 counter on
//! Arcbound Tracker. Modular 2"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ArcboundTracker.ArcboundTrackerTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), false)",
    after_first_spell,
)];

/// `SpellsCastWatcher`: up to the spell that triggered it, its caster (the trigger's controller) had already cast
/// another spell this turn
fn after_first_spell(game: &Game, t: &StackItem) -> bool {
    let Some(spell) = t.cast_spell else { return false };
    let Some(at) = game.watch.spells.iter().rposition(|s| s.card == spell) else { return false };
    let caster = game.watch.spells[at].caster;
    caster == t.controller && game.watch.spells[..=at].iter().filter(|s| s.caster == caster).count() > 1
}
