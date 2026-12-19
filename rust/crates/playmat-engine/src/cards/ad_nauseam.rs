//! Ad Nauseam: "Reveal the top card of your library and put that card into your hand. You lose life equal to its mana
//! value. You may repeat this process any number of times."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AdNauseam.AdNauseamEffect", apply)];

/// Loops while the controller chooses to continue and their library still has cards: moves the top card to hand,
/// loses life equal to its mana value, and reveals it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let source = cx.source_id();
    let zcc = game.obj(source).zcc;
    let message =
        "Reveal the top card of your library and put that card into your hand? You lose life equal to its mana value.";
    while choose_use(game, d, you, message)? {
        let Some(card) = game.player(you).library.first().copied() else { break };
        game.move_to(card, Zone::Hand);
        let mv = game.obj(card).def.mana_value() as i32;
        if mv > 0 {
            lose_life(game, you, mv);
        }
        game.revealed.push(crate::state::Revealed { source, zcc, paren: false, cards: vec![(card, Zone::Library)] });
    }
    Some(())
}
