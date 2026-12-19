//! Spoils of the Vault: "Name a card. Reveal cards from the top of your library until you reveal a card with that
//! name, then put that card into your hand. Exile all other cards revealed this way, and you lose 1 life for each of
//! the exiled cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpoilsOfTheVault.SpoilsOfTheVaultEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let card_name = game
        .obj(src)
        .chosen_name
        .clone()
        .or_else(|| game.names_chosen.iter().rev().find(|(id, _)| *id == src).map(|(_, n)| n.clone()));
    let Some(card_name) = card_name.filter(|n| !n.is_empty()) else { return Some(()) };
    let you = cx.controller();
    let mut to_reveal = Vec::new();
    let mut to_exile = Vec::new();
    let mut found = None;
    for card in game.player(you).library.clone() {
        to_reveal.push(card);
        if game.obj(card).def.name == card_name {
            found = Some(card);
            break;
        }
        to_exile.push(card);
    }
    if let Some(card) = found {
        game.move_to(card, Zone::Hand);
    }
    if !to_reveal.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source.0,
            zcc: cx.source.1,
            paren: false,
            cards: to_reveal.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    let exile_count = to_exile.len() as i32;
    for card in to_exile {
        game.move_to(card, Zone::Exile);
    }
    if exile_count > 0 {
        lose_life(game, you, exile_count);
    }
    Some(())
}
