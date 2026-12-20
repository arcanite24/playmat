//! Crown-Hunter Hireling: "When Crown-Hunter Hireling enters, you become the monarch.
//! Crown-Hunter Hireling can't attack unless defending player is the monarch."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "CrownHunterHireling.CrownHunterHirelingCantAttackEffect",
    is_source,
    &[Restrict::CantAttack(defender_not_monarch)],
)];

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn defender_not_monarch(game: &Game, cx: &StaticCx, _attacker: ObjId) -> bool {
    let Some(monarch) = game.monarch else {
        return true;
    };
    if game.seats() == 2 {
        let defender = 1 - cx.controller;
        monarch != defender
    } else {
        // Only checks whether no opponent is the monarch when more than two seats exist,
        // since `Restrict::CantAttack` does not receive a defending player.
        monarch == cx.controller
    }
}
