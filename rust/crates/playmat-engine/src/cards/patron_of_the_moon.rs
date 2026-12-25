//! Patron of the Moon: "Moonfolk offering. Flying. {1}: Put up to two land cards from your hand onto the
//! battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PatronOfTheMoon.PatronOfTheMoonEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let lands: Vec<ObjId> = hand.iter().copied().filter(|&id| game.has_type(id, CardType::Land)).collect();
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &hand,
        &lands,
        0,
        2,
        "up to two land cards to put onto the battlefield tapped",
    )?;
    for id in chosen {
        if game.obj(id).zone == Zone::Hand {
            game.entering_tapped = true;
            put_onto_battlefield(game, d, id, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
