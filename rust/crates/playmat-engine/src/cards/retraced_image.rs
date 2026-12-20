//! Retraced Image: "Reveal a card in your hand, then put that card onto the battlefield if it has the same name as a
//! permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RetracedImage.RetracedImageEffect", apply)];

/// Reveals a card chosen from the controller's hand and puts it onto the battlefield if a permanent shares its name.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if log::kept(game) {
        log::inform(game, format!("{} reveals {}", log::player(you), log::object(game, card)));
    }
    let name = game.obj(card).name().to_string();
    let matches = !name.is_empty()
        && game.battlefield.iter().any(|&p| !game.obj(p).phased_out && game.obj(p).name() == name);
    if matches && game.obj(card).zone == Zone::Hand {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
