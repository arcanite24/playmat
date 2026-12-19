//! Reincarnation: "Choose target creature. When that creature dies this turn, return a creature card from its owner's
//! graveyard to the battlefield under the control of that creature's owner."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Reincarnation.ReincarnationEffect", apply)];

/// Chooses a creature card from the dead creature's owner's graveyard and returns it to the battlefield under that
/// owner's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let died = cx
        .item
        .died
        .map(|(id, _)| id)
        .or_else(|| cx.item.delayed.as_ref().and_then(|dl| dl.fixed.first().map(|(id, _)| *id)))
        .or_else(|| cx.obj(0));
    let Some(died_id) = died else { return Some(()) };
    let owner = game.obj(died_id).owner;
    let cards: Vec<ObjId> = game
        .player(owner)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &cards, &cards, 1, 1, "")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, card, owner);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
