//! Hatchery Spider: "Undergrowth - When you cast this spell, reveal the top X cards of your library, where X is the
//! number of creature cards in your graveyard. You may put a green permanent card with mana value X or less from among
//! them onto the battlefield. Put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HatcherySpider.HatcherySpiderEffect", apply)];

/// Reveals the top X cards (X = creature cards in your graveyard), optionally puts one green permanent card with mana
/// value X or less onto the battlefield, and puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = game.player(you).graveyard.iter().filter(|c| game.has_type(**c, CardType::Creature)).count();
    if x == 0 {
        return Some(());
    }
    let revealed: Vec<ObjId> = game.player(you).library.iter().take(x).copied().collect();
    if revealed.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = revealed.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let possible: Vec<ObjId> = revealed
        .iter()
        .copied()
        .filter(|c| {
            let o = game.obj(*c);
            o.def.is_permanent_card()
                && game.colors(*c).contains(&crate::card::Color::G)
                && (o.def.mana_value() as usize) <= x
        })
        .collect();
    let picked = if possible.is_empty() {
        Vec::new()
    } else {
        let prompt = format!("green permanent card with mana value {x} or less");
        choose_cards(game, d, you, &revealed, &possible, 0, 1, &prompt)?
    };
    if let Some(&card) = picked.first() {
        if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    let rest: Vec<ObjId> =
        revealed.into_iter().filter(|c| !picked.contains(c) && game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
