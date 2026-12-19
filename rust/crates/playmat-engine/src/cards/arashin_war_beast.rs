//! Arashin War Beast: "Whenever Arashin War Beast deals combat damage to one or more blockers, manifest the top card of
//! your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ArashinWarBeast.ArashinWarBeastTriggeredAbility",
    "new DealsCombatDamageToACreatureTriggeredAbility($0, $1, true)",
    first_blocker_damaged,
)];

/// Matches combat damage dealt to a blocking creature, deduplicated to fire at most once per combat damage step by
/// keeping only the first currently blocking creature (in `blocked_by` order) that took combat damage from this
/// source. Rechecks on resolution pass unconditionally because the blocker may have died to SBAs.
fn first_blocker_damaged(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(target)) = item.targets.first().and_then(|ts| ts.first()) else {
        return false;
    };
    let target = *target;
    let src = item.card;
    let src_zcc = item.ability.map_or_else(|| game.obj(src).zcc, |(_, z)| z);
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).blocking.is_empty() {
        return false;
    }
    let damaged_blocker = |b: ObjId| {
        let bo = game.obj(b);
        bo.zone == Zone::Battlefield
            && !bo.blocking.is_empty()
            && game.watch.damage.iter().any(|seen| {
                seen.source == src
                    && seen.source_zcc == src_zcc
                    && seen.combat
                    && seen.amount > 0
                    && seen.to == Target::Obj(b)
                    && seen.to_zcc == bo.zcc
            })
    };
    let first = game
        .obj(src)
        .blocked_by
        .iter()
        .copied()
        .find(|b| damaged_blocker(*b))
        .unwrap_or(target);
    first == target
}
