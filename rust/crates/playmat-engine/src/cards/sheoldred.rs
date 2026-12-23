//! Sheoldred / The True Scriptures: "III -- Put all creature cards from all graveyards onto the battlefield under
//! your control. Exile The True Scriptures, then return it to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Sheoldred.SheoldredTrueScripturesEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for p in 0..game.seats() {
        for &c in game.player(p).graveyard.iter() {
            if game.obj(c).def.is(CardType::Creature) {
                cards.push(c);
            }
        }
    }
    if !cards.is_empty() && !put_cards(game, d, you, &cards, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
