//! Creeping Dread: "At the beginning of your upkeep, each player discards a card. Each opponent who discarded a card
//! that shares a card type with the card you discarded loses 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CreepingDread.CreepingDreadEffect", apply)];

const ALL_CARD_TYPES: &[CardType] = &[
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Kindred,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
];

fn card_types(game: &Game, id: ObjId) -> Vec<CardType> {
    ALL_CARD_TYPES.iter().copied().filter(|t| game.has_type(id, *t)).collect()
}

/// Controller chooses a card to discard, then each opponent chooses one (comparing types before discarding).
/// All chosen cards are discarded together, then each affected opponent loses 3 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).lost {
        return Some(());
    }
    let mut controller_types = Vec::new();
    let mut chosen: Vec<(Seat, ObjId)> = Vec::new();
    let hand = game.player(you).hand.clone();
    if !hand.is_empty() {
        if let Some(&card) = choose_cards(game, d, you, &hand, &hand, 1, 1, "discard")?.first() {
            controller_types = card_types(game, card);
            chosen.push((you, card));
        }
    }
    let n = game.seats();
    let opponents: Vec<Seat> = (1..n).map(|k| (you + k) % n).filter(|p| !game.player(*p).lost).collect();
    let mut affected = Vec::new();
    for opp in opponents {
        let hand = game.player(opp).hand.clone();
        if !hand.is_empty() {
            if let Some(&card) = choose_cards(game, d, opp, &hand, &hand, 1, 1, "discard")?.first() {
                if !controller_types.is_empty()
                    && card_types(game, card).iter().any(|t| controller_types.contains(t))
                {
                    affected.push(opp);
                }
                chosen.push((opp, card));
            }
        }
    }
    if !chosen.is_empty() {
        for (seat, card) in chosen {
            discard_card(game, seat, card);
        }
        game.discarded_cards();
    }
    for opp in affected {
        lose_life_by(game, opp, 3, Some(cx.source_id()), false);
    }
    Some(())
}
