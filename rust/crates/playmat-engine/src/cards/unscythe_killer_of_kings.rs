//! Unscythe, Killer of Kings: "Whenever a creature dealt damage by equipped creature this turn dies, you may
//! exile that card. If you do, create a 2/2 black Zombie creature token." (`UnscytheEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnscytheKillerOfKings.UnscytheEffect", apply).tokens(&["ZombieToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|&id| game.obj(id).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    for card in cards {
        game.move_to(card, Zone::Exile);
    }
    if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, 1);
    }
    Some(())
}
