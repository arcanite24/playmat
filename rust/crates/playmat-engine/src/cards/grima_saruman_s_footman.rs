//! Grima, Saruman's Footman: "Grima can't be blocked. Whenever Grima deals combat damage to a player, that player
//! exiles cards from the top of their library until they exile an instant or sorcery card. You may cast that card
//! without paying its mana cost. Then that player puts the exiled cards that weren't cast this way on the bottom of
//! their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GrimaSarumansFootman.GrimaSarumansFootmanEffect", apply)];

/// Exiles cards from the damaged player's library until an instant or sorcery card is exiled, offers the controller a
/// free cast of that card, then puts the remaining exiled cards on the bottom of that player's library randomly.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let mut exiled = Vec::new();
    for card in game.player(target_player).library.clone() {
        exiled.push(card);
        game.move_to(card, Zone::Exile);
        if game.has_type(card, CardType::Instant) || game.has_type(card, CardType::Sorcery) {
            super::breaching_dragonstorm::cast_for_free(game, d, you, card, |_, _| true)?;
            break;
        }
    }
    let rest: Vec<ObjId> = exiled.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    if !rest.is_empty() && !put_cards(game, d, target_player, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
