//! Images of the Past: "Return up to two target creature cards from your graveyard to the battlefield, then exile
//! those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ImagesOfThePast.ImagesOfThePastEffect", apply)];

/// For each legal target creature card in the graveyard, puts it onto the battlefield under your control and then
/// exiles it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for card in cx.objs(0) {
        if game.obj(card).zone != Zone::Graveyard {
            continue;
        }
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}
