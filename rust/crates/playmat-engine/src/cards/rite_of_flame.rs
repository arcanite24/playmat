//! Rite of Flame: "Add {R}{R}, then add {R} for each card named Rite of Flame in each graveyard."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiteOfFlame.RiteOfFlameManaEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut count = 0u32;
    for seat in 0..game.seats() {
        count += game
            .player(seat)
            .graveyard
            .iter()
            .filter(|&&id| game.obj(id).name() == "Rite of Flame")
            .count() as u32;
    }
    game.player_mut(cx.controller()).add_pool_mana(Mana::of(Color::R, count + 2), false, false);
    Some(())
}
