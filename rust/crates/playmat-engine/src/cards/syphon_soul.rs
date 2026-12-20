//! Syphon Soul: "Syphon Soul deals 2 damage to each other player. You gain life equal to the damage dealt this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SyphonSoul.SyphonSoulEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut dealt = 0;
    for offset in 1..seats {
        let p = (you + offset) % seats;
        if !game.player(p).lost {
            dealt += deal_damage(game, cx.source_id(), Target::Player(p), 2, false);
        }
    }
    if dealt > 0 {
        gain_life(game, you, dealt);
    }
    Some(())
}
