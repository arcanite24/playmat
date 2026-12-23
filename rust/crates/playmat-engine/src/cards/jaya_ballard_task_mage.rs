//! Jaya Ballard, Task Mage: "{1}{R}, {T}, Discard a card: Jaya Ballard, Task Mage deals 3 damage to any target.
//! A creature dealt damage this way can't be regenerated this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "JayaBallardTaskMage.CantRegenerateEffect",
    Rule::CantRegenerate(applies),
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.damaged_by_source.iter().any(|&(src, creature, czcc)| src == cx.source && creature == id && czcc == zcc)
}
