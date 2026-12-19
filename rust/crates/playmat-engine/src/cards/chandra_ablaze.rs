//! Chandra Ablaze:
//! +1: Discard a card. If a red card is discarded this way, Chandra Ablaze deals 4 damage to any target.
//! -2: Each player discards their hand, then draws three cards.
//! -7: Cast any number of red instant and/or sorcery cards from your graveyard without paying their mana costs.

use super::*;
use crate::card::Filter;

const RED_DISCARD_MARK: &str = "chandra_ablaze_red";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChandraAblaze.ChandraAblazeDiscardCardEffect", discard_card_effect),
    Handler::effect("ChandraAblaze.ChandraAblazeDamageEffect", damage_effect),
    Handler::effect("ChandraAblaze.ChandraAblazeCastCardsEffect", cast_cards_effect),
];

/// Discards a card from the controller's hand and marks the source if the discarded card was red.
fn discard_card_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    game.obj_mut(src).marks.retain(|m| m != RED_DISCARD_MARK);
    let hand: Vec<ObjId> = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let is_red = game.colors(card).contains(&Color::R);
    discard_card(game, you, card);
    if is_red {
        game.obj_mut(src).marks.push(RED_DISCARD_MARK.to_string());
    }
    Some(())
}

/// Deals 4 damage to any target if a red card was discarded by Chandra Ablaze's discard effect.
fn damage_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let was_red = {
        let marks = &mut game.obj_mut(src).marks;
        let had = marks.iter().any(|m| m == RED_DISCARD_MARK);
        marks.retain(|m| m != RED_DISCARD_MARK);
        had
    };
    if was_red {
        if let Some(target) = cx.target(0) {
            deal_damage(game, src, target, 4, false);
        }
    }
    Some(())
}

/// Casts any number of red instant and/or sorcery cards from the controller's graveyard without paying their mana
/// costs.
fn cast_cards_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            game.colors(c).contains(&Color::R)
                && (game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
        })
        .collect();
    let empty = Filter(Vec::new());
    while !cards.is_empty() {
        let before = cards.len();
        if !cast_one_for_free_from(game, d, you, src, &empty, &cards) {
            return None;
        }
        cards.retain(|&c| game.obj(c).zone == Zone::Graveyard);
        if cards.len() == before {
            break;
        }
    }
    Some(())
}
