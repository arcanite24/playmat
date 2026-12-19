//! Terminus: "Put all creatures on the bottom of their owners' libraries."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Terminus.TerminusEffect", apply)];

/// For each player in turn order starting with the controller, puts all creatures that player owns on the bottom of
/// their library in an order of that player's choice.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let cards: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.has_type(id, CardType::Creature) && game.obj(id).owner == p)
            .collect();
        if !put_on_library(game, d, p, &cards, false, true) {
            return None;
        }
    }
    Some(())
}
