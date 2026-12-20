//! Creeping Bloodsucker: "At the beginning of your upkeep, Creeping Bloodsucker deals 1 damage to each opponent.
//! You gain life equal to the damage dealt this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CreepingBloodsucker.CreepingBloodsuckerEffect", apply)];

/// Deals 1 damage to each opponent in turn order, then gains life equal to the total damage actually dealt.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut dealt = 0i32;
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost || p == you || game.is_ally(you, p) {
            continue;
        }
        dealt += deal_damage(game, cx.source_id(), Target::Player(p), 1, false);
    }
    if dealt > 0 {
        gain_life(game, you, dealt);
    }
    Some(())
}
