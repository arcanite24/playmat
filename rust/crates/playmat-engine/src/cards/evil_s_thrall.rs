//! Evil's Thrall: "Gain control of target creature until end of turn. If you control a Villain with greater mana value
//! than that creature, gain control of that creature until the end of your next turn instead. Untap that creature. It
//! gains haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("EvilsThrall.EvilsThrallPredicate", greater_mv_than_target)];

/// `EvilsThrallPredicate`: true when `id` has greater mana value than the spell's first target creature.
fn greater_mv_than_target(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = game.resolving_item.as_ref().filter(|i| source.is_none_or(|s| i.card == s)) else {
        return false;
    };
    let Some(Target::Obj(creature)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    game.obj(creature).zone == Zone::Battlefield
        && game.obj(id).def.mana_value() > game.obj(creature).def.mana_value()
}
