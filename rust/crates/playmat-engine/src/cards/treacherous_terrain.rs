//! Treacherous Terrain: "Treacherous Terrain deals damage to each opponent equal to the number of lands that
//! player controls. Basic landcycling {2}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TreacherousTerrain.TreacherousTerrainEffect", apply)];

/// Deals damage to each opponent equal to the number of lands that opponent controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let lands: Vec<ObjId> = game.battlefield.iter().copied().filter(|&o| game.has_type(o, CardType::Land)).collect();
    let seats = game.seats();
    for i in 1..seats {
        let opp = (you + i) % seats;
        if game.player(opp).lost {
            continue;
        }
        let amount = lands.iter().filter(|&&l| game.obj(l).controller == opp).count() as i32;
        if amount > 0 {
            deal_damage(game, src, Target::Player(opp), amount, false);
        }
    }
    Some(())
}
