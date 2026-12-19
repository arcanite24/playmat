//! Soulbright Flamekin: "{2}: Target creature gains trample until end of turn. If this is the third time this
//! ability has resolved this turn, you may add {R}{R}{R}{R}{R}{R}{R}{R}."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulbrightFlamekin.SoulbrightFlamekinEffect", apply)];

/// Offers the controller the option to add eight red mana to their mana pool.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if choose_use(game, d, you, "Add {R}{R}{R}{R}{R}{R}{R}{R}?")? {
        game.player_mut(you).add_pool_mana(Mana::of(Color::R, 8), false, false);
    }
    Some(())
}
