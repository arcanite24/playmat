//! Embiggen: "Target non-Brushwagg creature gets +1/+1 until end of turn for each supertype, card type, and subtype it
//! has."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Embiggen.EmbiggenEffect", apply)];

const SUPERTYPES: [&str; 5] = ["BASIC", "LEGENDARY", "ONGOING", "SNOW", "WORLD"];
const CARD_TYPES: [CardType; 9] = [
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

/// Boosts the target creature by +1/+1 until end of turn for each supertype, card type, and subtype it has.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let supertypes = SUPERTYPES.iter().filter(|s| game.has_supertype(target, s)).count() as i32;
    let card_types = CARD_TYPES.iter().filter(|t| game.has_type(target, **t)).count() as i32;
    let mut subtypes: Vec<String> = Vec::new();
    let mut add_if_has = |s: &str| {
        if !subtypes.iter().any(|existing| existing == s) && game.has_subtype(target, s) {
            subtypes.push(s.to_string());
        }
    };
    let own_subtypes: Vec<String> = game.obj(target).def.subtypes.clone();
    for s in &own_subtypes {
        add_if_has(s);
    }
    let added: Vec<String> = game.added_subtypes(target).iter().map(|s| s.to_string()).collect();
    for s in &added {
        add_if_has(s);
    }
    for &s in CREATURE_TYPES {
        add_if_has(s);
    }
    for &s in crate::card::NON_CREATURE_TYPES {
        add_if_has(s);
    }
    let count = supertypes + card_types + subtypes.len() as i32;
    if count > 0 {
        boost(game, target, count, count, Duration::EndOfTurn);
    }
    Some(())
}
