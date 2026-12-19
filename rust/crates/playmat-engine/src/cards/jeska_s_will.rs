//! Jeska's Will: "Choose one. If you control a commander as you cast this spell, you may choose both instead.
//! - Add {R} for each card in target opponent's hand.
//! - Exile the top three cards of your library. You may play them this turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("JeskasWill.JeskasWillEffect", apply)];

/// Adds {R} to the controller's mana pool for each card in the targeted opponent's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let n = game.player(opponent).hand.len() as u32;
    if n > 0 {
        game.player_mut(you).mana_pool.colored[Color::R.index()] += n;
    }
    Some(())
}
