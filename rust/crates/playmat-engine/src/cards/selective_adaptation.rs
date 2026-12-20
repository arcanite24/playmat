//! Selective Adaptation: "Reveal the top seven cards of your library. Choose from among them a card with flying, a
//! card with first strike, and so on for double strike, deathtouch, haste, hexproof, indestructible, lifelink, menace,
//! reach, trample, and vigilance. Put one of the chosen cards onto the battlefield, the other chosen cards into your
//! hand, and the rest into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SelectiveAdaptation.SelectiveAdaptationEffect", apply)];

fn is_permanent_card(game: &Game, id: ObjId) -> bool {
    game.obj(id).def.types.iter().any(|t| {
        matches!(
            t,
            CardType::Artifact
                | CardType::Battle
                | CardType::Creature
                | CardType::Enchantment
                | CardType::Land
                | CardType::Planeswalker
        )
    })
}

fn has_keyword(game: &Game, id: ObjId, kind: u8) -> bool {
    match kind {
        0 => game.has_ability(id, &AbilityDef::FlyingAbility),
        1 => game.has_ability(id, &AbilityDef::FirstStrikeAbility),
        2 => game.has_ability(id, &AbilityDef::DoubleStrikeAbility),
        3 => game.has_ability(id, &AbilityDef::DeathtouchAbility),
        4 => game.has_ability(id, &AbilityDef::HasteAbility),
        5 => {
            game.has_ability(id, &AbilityDef::HexproofAbility)
                || game.obj(id).def.abilities.iter().any(|a| matches!(a, AbilityDef::HexproofFromAbility { .. }))
        }
        6 => game.has_ability(id, &AbilityDef::IndestructibleAbility),
        7 => game.has_ability(id, &AbilityDef::LifelinkAbility),
        8 => game.has_ability(id, &AbilityDef::MenaceAbility),
        9 => game.has_ability(id, &AbilityDef::ReachAbility),
        10 => game.has_ability(id, &AbilityDef::TrampleAbility),
        11 => game.has_ability(id, &AbilityDef::VigilanceAbility),
        _ => false,
    }
}

/// Reveals the top seven cards, sequentially offers up to one card per keyword from the revealed set whenever an
/// unchosen card has that keyword, puts one chosen permanent card onto the battlefield, the other chosen cards into
/// hand, and the rest into the graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let top7: Vec<ObjId> = game.player(you).library.iter().take(7).copied().collect();
    if top7.is_empty() {
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    let shown = top7.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    let mut to_grave = top7.clone();
    let mut to_hand: Vec<ObjId> = Vec::new();
    for kind in 0u8..12 {
        if !to_grave.iter().any(|&c| has_keyword(game, c, kind)) {
            continue;
        }
        let possible: Vec<ObjId> = top7.iter().copied().filter(|&c| has_keyword(game, c, kind)).collect();
        let chosen = choose_cards(game, d, you, &top7, &possible, 0, 1, "")?;
        if let Some(&card) = chosen.first() {
            if !to_hand.contains(&card) {
                to_hand.push(card);
            }
            to_grave.retain(|&c| c != card);
        }
    }
    if to_grave.is_empty() {
        return Some(());
    }
    let permanents: Vec<ObjId> = to_hand.iter().copied().filter(|&c| is_permanent_card(game, c)).collect();
    if !permanents.is_empty() {
        let chosen = choose_cards(game, d, you, &to_hand, &permanents, 1, 1, "")?;
        if let Some(&card) = chosen.first() {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                to_hand.retain(|&c| c != card);
            }
        }
    }
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    for c in to_grave {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
