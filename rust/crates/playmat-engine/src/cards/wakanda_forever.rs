//! Wakanda Forever!: "Reveal the top six cards of your library. You may put a permanent card from among them onto the
//! battlefield with an indestructible counter on it. You may put a permanent card from among them into your hand. Put
//! the rest into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WakandaForever.WakandaForeverEffect", apply)];

/// Reveals the top six cards of the library, optionally puts one permanent card onto the battlefield with an
/// indestructible counter, optionally puts one remaining permanent card into hand, and puts the rest into graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    if !cards.is_empty() {
        let cur_zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc: cur_zcc,
            paren: false,
            cards: cards.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    let rule = item_rule(game, cx.item);
    if !cards.is_empty() {
        let matching: Vec<ObjId> =
            cards.iter().copied().filter(|&c| game.obj(c).def.is_permanent_card()).collect();
        let chosen = choose_cards(game, d, you, &cards, &matching, 0, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            if game.obj(card).zone == Zone::Library {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
                if game.obj(card).zone == Zone::Battlefield {
                    add_counters_by(game, card, "indestructible", 1, Some(you));
                }
            }
        }
    }
    cards.retain(|&c| game.obj(c).zone == Zone::Library);
    if !cards.is_empty() {
        let matching: Vec<ObjId> =
            cards.iter().copied().filter(|&c| game.obj(c).def.is_permanent_card()).collect();
        let chosen = choose_cards(game, d, you, &cards, &matching, 0, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            if game.obj(card).zone == Zone::Library {
                game.move_to(card, Zone::Hand);
            }
        }
    }
    cards.retain(|&c| game.obj(c).zone == Zone::Library);
    for card in cards {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Graveyard);
        }
    }
    Some(())
}
