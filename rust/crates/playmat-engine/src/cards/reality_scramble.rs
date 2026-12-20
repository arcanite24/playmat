//! Reality Scramble: "Put target permanent you own on the bottom of your library. Reveal cards from the top of your
//! library until you reveal a card that shares a card type with that permanent. Put that card onto the battlefield
//! and the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RealityScramble.RealityScrambleEffect", apply)];

const ALL_TYPES: [CardType; 9] = [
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

/// Puts the targeted permanent on the bottom of its owner's library, reveals from the top of your library until a
/// card shares a card type with it, puts that card onto the battlefield, and bottoms the rest in random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let types: Vec<CardType> = ALL_TYPES.iter().copied().filter(|&t| game.has_type(perm, t)).collect();
    to_library(game, perm, false);
    let lib = game.player(you).library.clone();
    let mut revealed = Vec::new();
    let mut found = None;
    for card in lib {
        revealed.push(card);
        if types.iter().any(|&t| game.has_type(card, t)) {
            found = Some(card);
            break;
        }
    }
    if let Some(card) = found {
        revealed.retain(|&c| c != card);
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    if !put_on_library(game, d, you, &revealed, false, false) {
        return None;
    }
    Some(())
}
