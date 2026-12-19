//! Incite Rebellion: "For each player, Incite Rebellion deals damage to that player and each creature that player
//! controls equal to the number of creatures they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InciteRebellion.InciteRebellionEffect", apply)];

/// In turn order starting with the controller, each player and each creature they control takes damage equal to the
/// number of creatures that player controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let src = cx.source_id();
    for k in 0..game.seats() {
        let p = (ctrl + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let count = game
            .battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .count() as i32;
        if count > 0 {
            deal_damage(game, src, Target::Player(p), count, false);
            let creatures: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
                .collect();
            for c in creatures {
                deal_damage(game, src, Target::Obj(c), count, false);
            }
        }
    }
    Some(())
}
