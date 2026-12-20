//! Pippin, Guard of the Citadel: "Vigilance. Ward {1}. {T}: Another target creature you control gains protection
//! from the card type of your choice until end of turn."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("PippinGuardOfTheCitadel.PippinGuardOfTheCitadelEffect", apply)];

const CARD_TYPES: &[(&str, CardType)] = &[
    ("Artifact", CardType::Artifact),
    ("Battle", CardType::Battle),
    ("Creature", CardType::Creature),
    ("Enchantment", CardType::Enchantment),
    ("Instant", CardType::Instant),
    ("Kindred", CardType::Kindred),
    ("Land", CardType::Land),
    ("Planeswalker", CardType::Planeswalker),
    ("Sorcery", CardType::Sorcery),
];

/// Prompts the controller to choose a card type and grants the targeted creature protection from it until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let choices: Vec<String> = CARD_TYPES.iter().map(|(name, _)| (*name).to_string()).collect();
    let q = Query::Choice { message: "Choose a card type".into(), choices };
    let chosen_type = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break CARD_TYPES.iter().find(|(name, _)| *name == t).map(|(_, ty)| *ty),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if let Some(chosen_type) = chosen_type {
        let ability = AbilityDef::ProtectionAbility {
            filter: Filter::of(vec![Pred::Type { t: chosen_type }]),
            permanent_only: false,
        };
        grant(game, target, &ability);
    }
    Some(())
}
