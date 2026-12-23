//! Archon of Valor's Reach: "As Archon of Valor's Reach enters, choose artifact, enchantment, instant, sorcery,
//! or planeswalker. Players can't cast spells of the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "ArchonOfValorsReach.ArchonOfValorsReachReplacementEffect",
    Rule::CantCast(cant_cast),
)];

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

fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(chosen) = game.obj(cx.source).chosen_type.as_deref().and_then(card_type_from_name) else {
        return false;
    };
    face.is(chosen)
}
