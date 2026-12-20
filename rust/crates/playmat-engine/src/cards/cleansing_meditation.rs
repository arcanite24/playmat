//! Cleansing Meditation: "Destroy all enchantments. Threshold: If seven or more cards are in your graveyard, instead
//! destroy all enchantments, then return all cards in your graveyard destroyed this way to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CleansingMeditation.CleansingMeditationEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let threshold = game.player(you).graveyard.len() >= 7;
    let enchantments: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_type(p, CardType::Enchantment)).collect();
    let mut to_return = Vec::new();
    for p in enchantments {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let owned_by_you = game.obj(p).owner == you;
        let token = game.obj(p).token;
        let zcc_before = game.obj(p).zcc;
        destroy(game, p);
        if threshold
            && owned_by_you
            && !token
            && game.obj(p).zcc == zcc_before + 1
            && game.obj(p).zone == Zone::Graveyard
        {
            to_return.push(p);
        }
    }
    if threshold && !to_return.is_empty() && !put_cards(game, d, you, &to_return, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
