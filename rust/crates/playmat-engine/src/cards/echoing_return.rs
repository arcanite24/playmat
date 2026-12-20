//! Echoing Return: "Return target creature card and all other cards with the same name as that card from your
//! graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoingReturn.EchoingReturnEffect", apply)];

/// Returns the targeted creature card and every other card in your graveyard sharing its name to your hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let name = game.obj(card).name().to_string();
    let mut cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| c == card || (!name.is_empty() && game.obj(c).name() == name))
        .collect();
    if !cards.contains(&card) {
        cards.insert(0, card);
    }
    for c in cards {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
