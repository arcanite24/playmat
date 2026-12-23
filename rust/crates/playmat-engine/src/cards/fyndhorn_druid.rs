//! Fyndhorn Druid: "When Fyndhorn Druid dies, if it was blocked this turn, you gain 4 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("FyndhornDruid.FyndhornDruidCondition", was_blocked)];

fn was_blocked(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    let zcc = if o.zone == Zone::Battlefield {
        o.zcc
    } else if let Some(l) = game.watch.left_battlefield.iter().rev().find(|l| l.id == source) {
        l.zcc
    } else {
        o.zcc
    };
    game.watch.blocks.iter().any(|&(_, (attacker, azcc))| attacker == source && azcc == zcc)
}
