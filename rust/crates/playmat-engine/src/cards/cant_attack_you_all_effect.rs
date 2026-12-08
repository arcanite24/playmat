//! `CantAttackYouAllEffect(WhileOnBattlefield[, filter[, true]])`: "Creatures [matching filter] can't attack you
//! [or planeswalkers you control]." (Blazing Archon, Sandwurm Convergence). In a duel every defender an opponent's
//! creature can attack is you or a planeswalker of yours, so a matching creature an opponent controls can't attack at all.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("CantAttackYouAllEffect", applies, &[Restrict::CantAttack(no_attack)]).args(&[
        "while_on_battlefield",
        "filter",
        "one_of:true",
    ])];

fn applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    cx.opponent(game.obj(attacker).controller)
        && match cx.filters.first() {
            Some(f) => game.filter_matches(f, cx.controller, Some(cx.source), attacker),
            None => game.has_type(attacker, CardType::Creature),
        }
}

fn no_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
