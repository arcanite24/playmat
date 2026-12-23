//! Beastmaster Ascension: "Whenever a creature you control attacks, you may put a quest counter on Beastmaster
//! Ascension. As long as Beastmaster Ascension has seven or more quest counters on it, creatures you control get
//! +5/+5."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BeastmasterAscension.BeastmasterAscensionEffect",
    affects,
    Layer::ModifyPt(modify_pt),
)];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || src.counter("quest") < 7 {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == cx.controller && game.has_type(id, CardType::Creature)
}

fn modify_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (5, 5)
}
