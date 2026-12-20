//! Heed the Mists: "Mill a card, then draw cards equal to the milled card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeedTheMists.HeedTheMistsEffect", apply)];

/// Mills one card from the controller's library and draws cards equal to its mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut total_mv = 0usize;
    if let Some(c) = game.player(you).library.first().copied() {
        note(game, EventKind::Milled, Some(you), None, None, 1);
        game.move_to(c, Zone::Graveyard);
        total_mv = game.obj(c).def.mana_value() as usize;
    }
    draw(game, you, total_mv);
    Some(())
}
