//! Champion of Lambholt: "Creatures with power less than Champion of Lambholt's power can't block creatures you control.
//! Whenever another creature you control enters, put a +1/+1 counter on Champion of Lambholt."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "ChampionOfLambholt.ChampionOfLambholtEffect",
    all_permanents,
    &[Restrict::CantBlock(power_less_than_source)],
)];

fn all_permanents(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn power_less_than_source(game: &Game, cx: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || game.obj(attacker).controller != cx.controller {
        return false;
    }
    game.power_toughness(blocker).0 < game.power_toughness(cx.source).0
}
