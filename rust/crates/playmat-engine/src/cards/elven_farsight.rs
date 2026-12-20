//! Elven Farsight: "Scry 3, then you may reveal the top card of your library. If a creature card is revealed this
//! way, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElvenFarsight.ElvenFarsightEffect", apply)];

/// Scries 3, optionally reveals the top card of the controller's library, and draws a card if that card is a
/// creature card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    if !scry(game, d, you, 3, &rule) {
        return None;
    }
    let Some(&top) = game.player(you).library.first() else { return Some(()) };
    let message = format!("Reveal {}?", game.obj(top).name());
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    let src = cx.source_id();
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: game.obj(src).zcc,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    if game.has_type(top, CardType::Creature) {
        dredge_or_draw(game, d, you, 1);
    }
    (!d.stopped()).then_some(())
}
