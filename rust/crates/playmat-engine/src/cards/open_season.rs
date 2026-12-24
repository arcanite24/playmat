//! Open Season: "Creatures your opponents control with bounty counters on them can't activate abilities.
//! Bounty - Whenever a creature an opponent controls with a bounty counter on it dies, that creature's controller loses
//! 2 life. Each other player gains 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("OpenSeason.OpenSeasonRestrictionEffect", Rule::CantUseActivatedAbilities(cant_activate)),
    Handler::effect("OpenSeason.OpenSeasonEffect", apply),
];

fn cant_activate(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && !o.phased_out
        && o.controller != cx.controller
        && game.has_type(id, CardType::Creature)
        && o.counter("bounty") > 0
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let skipped = cx.player(0);
    for p in 0..game.seats() {
        if Some(p) == skipped || game.player(p).lost {
            continue;
        }
        gain_life(game, p, 2);
    }
    Some(())
}
