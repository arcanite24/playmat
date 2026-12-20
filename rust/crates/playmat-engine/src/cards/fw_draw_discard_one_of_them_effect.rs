//! `DrawDiscardOneOfThemEffect(cardsToDraw)`: "draw N cards, then discard one of them"
//! (Casting of Bones, Krovikan Sorcerer, Soldevi Sage).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrawDiscardOneOfThemEffect", apply).args(&["int"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(n) = cx.arg_int(0) else { return Some(()) };
    if n <= 0 {
        return Some(());
    }
    let initial_hand: Vec<ObjId> = game.player(you).hand.clone();
    draw(game, you, n as usize);
    let drawn: Vec<ObjId> =
        game.player(you).hand.iter().copied().filter(|id| !initial_hand.contains(id)).collect();
    if !drawn.is_empty() {
        let chosen = choose_cards(game, d, you, &drawn, &drawn, 1, 1, "card to discard")?;
        if let Some(&card) = chosen.first() {
            if game.obj(card).zone == Zone::Hand {
                discard_card(game, you, card);
                game.discarded_cards();
            }
        }
    }
    Some(())
}
