//! Thrasios, Triton Hero: "{4}: Scry 1, then reveal the top card of your library. If it's a land card, put it onto
//! the battlefield tapped. Otherwise, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThrasiosTritonHero.ThrasiosTritonHeroEffect", apply)];

/// Scries 1, reveals the top card of the controller's library, puts it onto the battlefield tapped if it is a land,
/// or otherwise draws a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !scry(game, d, you, 1, "Scry 1") {
        return None;
    }
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let src = cx.source_id();
    let cur_zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: cur_zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Land) {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            game.obj_mut(card).tapped = true;
        }
    } else {
        draw(game, you, 1);
    }
    Some(())
}
