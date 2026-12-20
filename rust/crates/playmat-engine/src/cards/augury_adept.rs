//! Augury Adept: "Whenever Augury Adept deals combat damage to a player, reveal the top card of your library and put
//! that card into your hand. You gain life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AuguryAdept.AuguryAdeptEffect", apply)];

/// Reveals the top card of the controller's library, puts it into their hand, and gains life equal to its mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(card, game.obj(card).zone)],
    });
    game.move_to(card, Zone::Hand);
    let cmc = game.obj(card).def.mana_value() as i32;
    if cmc > 0 {
        gain_life(game, you, cmc);
    }
    Some(())
}
