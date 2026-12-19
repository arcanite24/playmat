//! Bag of Tricks: "{4}{G}, {T}: Roll a d8. Reveal cards from the top of your library until you reveal a creature card
//! with mana value equal to the result. Put that card onto the battlefield and the rest on the bottom of your library
//! in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BagOfTricks.BagOfTricksEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let result = roll_die(game, you, 8, cx.source_id());
    if result <= 0 {
        return Some(());
    }
    let mut revealed = Vec::new();
    for card in game.player(you).library.clone() {
        revealed.push(card);
        let def = &game.obj(card).def;
        if def.is(CardType::Creature) && def.mana_value() as i32 == result {
            put_onto_battlefield(game, d, card, you);
            break;
        }
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
