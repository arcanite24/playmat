//! Umori, the Collector:
//! - Companion: Each nonland card in your starting deck shares a card type.
//! - As Umori, the Collector enters the battlefield, choose a card type.
//! - Spells you cast of the chosen type cost {1} less to cast.

use super::*;
use crate::card::ManaCost;

const CARD_TYPES: &[&str] = &[
    "Artifact",
    "Battle",
    "Creature",
    "Enchantment",
    "Instant",
    "Kindred",
    "Land",
    "Planeswalker",
    "Sorcery",
];

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UmoriTheCollector.ChooseCardTypeEffect", choose_card_type),
    Handler::cost("UmoriTheCollector.SpellsCostReductionAllOfChosenCardTypeEffect", CostKind::Reduce, applies, reduce)
        .args(&["filter", "int", "bool"]),
];

fn card_type_from_name(name: &str) -> Option<CardType> {
    match name {
        "Artifact" => Some(CardType::Artifact),
        "Battle" => Some(CardType::Battle),
        "Creature" => Some(CardType::Creature),
        "Enchantment" => Some(CardType::Enchantment),
        "Instant" => Some(CardType::Instant),
        "Kindred" => Some(CardType::Kindred),
        "Land" => Some(CardType::Land),
        "Planeswalker" => Some(CardType::Planeswalker),
        "Sorcery" => Some(CardType::Sorcery),
        _ => None,
    }
}

/// `ChooseCardTypeEffect`: prompts the controller to choose one card type as Umori enters and saves it on the object.
fn choose_card_type(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let id = cx.source_id();
    let choices: Vec<String> = CARD_TYPES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose a card type".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if log::kept(game) {
        let line = format!("{}: {} has chosen: {}", log::object(game, id), log::player(you), chosen);
        log::inform(game, line);
    }
    game.obj_mut(id).add_info("chosen type", &format!("Chosen type: {}", chosen));
    game.obj_mut(id).chosen_type = Some(chosen);
    Some(())
}

/// Matches spells (optionally only those you cast) that have the chosen card type and pass the filter.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() {
        return false;
    }
    if cx.arg_bool(2) && of.seat != cx.controller {
        return false;
    }
    let Some(chosen) = game.obj(cx.source).chosen_type.as_deref() else { return false };
    let Some(ty) = card_type_from_name(chosen) else { return false };
    let matches_type = if std::ptr::eq(of.face, &*game.obj(of.card).def) {
        game.has_type(of.card, ty)
    } else {
        of.face.is(ty)
    };
    if !matches_type {
        return false;
    }
    cx.filters.first().is_none_or(|f| face_matches(game, f, of.seat, cx.source, of.card, of.face))
}

/// Reduces the spell's generic mana cost by the handler's amount argument.
fn reduce(_: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = cx.arg_int(1).unwrap_or(0).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
