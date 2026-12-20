//! Mindshrieker: "Flying. {2}: Target player mills a card. Mindshrieker gets +X/+X until end of turn, where X is
//! the milled card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mindshrieker.MindshriekerEffect", apply)];

/// Target player mills a card, and Mindshrieker gets +X/+X until end of turn, where X is that card's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let Some(top) = game.player(p).library.first().copied() else {
        return Some(());
    };
    note(game, EventKind::Milled, Some(p), None, None, 1);
    game.move_to(top, Zone::Graveyard);
    let cmc = if game.obj(top).zone == Zone::Graveyard {
        game.obj(top).def.mana_value() as i32
    } else {
        0
    };
    if cmc > 0 && cx.source_on_battlefield(game) {
        boost(game, cx.source_id(), cmc, cmc, Duration::EndOfTurn);
    }
    Some(())
}
