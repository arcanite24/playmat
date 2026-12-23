//! Overclocked Electromancer: "Whenever Overclocked Electromancer deals combat damage to a creature, if that
//! creature was dealt excess damage this turn, you get X {E}, where X is that excess damage."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("OverclockedElectromancer.OverclockedElectromancerPredicate", had_excess_damage),
    Handler::value("OverclockedElectromancer.OverclockedElectromancerValue", excess_value),
];

fn excess_for(game: &Game, id: ObjId) -> i32 {
    let zcc = game.obj(id).zcc;
    game.watch
        .damage
        .iter()
        .filter(|d| d.to == Target::Obj(id) && d.to_zcc == zcc && d.excess > 0)
        .map(|d| d.excess)
        .sum()
}

fn had_excess_damage(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    excess_for(game, id) > 0
}

fn excess_value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(item) = game.resolving_item.as_ref() else { return 0 };
    let Some(Target::Obj(id)) = item.targets.first().and_then(|v| v.first()) else {
        return 0;
    };
    excess_for(game, *id)
}
