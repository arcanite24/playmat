//! Genestealer Locus: "Neurotraumal Rod: Whenever a creature attacks you, it gets -1/-0 until end of turn. Whenever a
//! creature attacks one of your opponents, it gets +0/+1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "GenestealerLocus.GenestealerLocusTriggeredAbility",
    "new AttacksAllTriggeredAbility(new BoostTargetEffect(0, 1, Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    attacks_opponent,
)];

/// `ATTACKER_DECLARED`: the attacking creature (the trigger's target pointer) is attacking one of your opponents
/// (not a planeswalker they control). Checked as it triggers only.
fn attacks_opponent(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else { return false };
    let o = game.obj(attacker);
    o.attacking_pw.is_none() && o.attacking.is_some_and(|p| p != item.controller)
}
