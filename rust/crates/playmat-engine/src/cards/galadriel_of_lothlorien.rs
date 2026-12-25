//! Galadriel of Lothlorien: "Whenever you scry, you may reveal the top card of your library. If a land card is
//! revealed this way, put it onto the battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GaladrielOfLothlorien.GaladrielOfLothlorienEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Land) {
        game.obj_mut(card).tapped = true;
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
