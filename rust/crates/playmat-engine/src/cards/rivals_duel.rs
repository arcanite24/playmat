//! Rivals' Duel: "Choose two target creatures that share no creature types. Those creatures fight each other."

use super::*;
use super::invasion_of_new_capenna::share_creature_types;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RivalsDuel.RivalsDuelEffect", apply),
    Handler::target(
        "RivalsDuel.RivalsDuelTarget",
        "new TargetPermanent(2, 2, StaticFilters.FILTER_PERMANENT_CREATURE, false)",
        can_target,
    ),
];

/// The two target creatures fight each other.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&id| game.obj(id).zone == Zone::Battlefield && game.has_type(id, CardType::Creature))
        .collect();
    if perms.len() < 2 {
        return Some(());
    }
    let (a, b) = (perms[0], perms[1]);
    let pa = game.power_toughness(a).0;
    let pb = game.power_toughness(b).0;
    deal_damage(game, b, Target::Obj(a), pb, false);
    deal_damage(game, a, Target::Obj(b), pa, false);
    fire_fight_triggers(game, a, b);
    Some(())
}

/// `canTarget`: shares no creature types with any other creature chosen so far.
fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    !game.chosen_before.iter().any(|t| match t {
        Target::Obj(o) => *o != id && game.obj(*o).zone == Zone::Battlefield && share_creature_types(game, *o, id),
        Target::Player(_) => false,
    })
}
