//! Glimpse of Tomorrow: "Suspend 3, {R}{R}. Shuffle all permanents you own into your library, then reveal that many
//! cards from the top of your library. Put all non-Aura permanent cards revealed this way onto the battlefield, then
//! do the same for Aura cards, then put the rest on the bottom of your library in a random order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("GlimpseOfTomorrow.GlimpseOfTomorrowEffect", apply)];

/// Shuffles all permanents the controller owns into their library, reveals that many top cards, puts non-Aura
/// permanents then Auras onto the battlefield, and bottoms the rest in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let owned: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.obj(p).owner == you)
        .collect();
    let count = owned.len();
    if !put_cards(game, d, you, &owned, PutCards::Shuffle) {
        return None;
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(count).copied().collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    }
    let non_auras: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|&c| {
            let def = &game.obj(c).def;
            def.is_permanent_card() && !def.has_subtype("Aura")
        })
        .collect();
    if !put_cards(game, d, you, &non_auras, PutCards::Battlefield) {
        return None;
    }
    let auras: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|&c| {
            if game.obj(c).zone != Zone::Library {
                return false;
            }
            let def = &game.obj(c).def;
            def.is_permanent_card() && def.has_subtype("Aura")
        })
        .collect();
    if !put_cards(game, d, you, &auras, PutCards::Battlefield) {
        return None;
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !put_cards(game, d, you, &rest, PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
