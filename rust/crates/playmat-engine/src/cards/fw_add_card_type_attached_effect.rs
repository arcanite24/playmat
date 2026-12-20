//! `AddCardTypeAttachedEffect(cardType, attachmentType)`:
//! the attached permanent is the given card type in addition to its other types.
//! (Silverskin Armor, Transmogrifying Licid, Unable to Scream)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AddCardTypeAttachedEffect",
    attached,
    Layer::CardType(add_type),
)
.args(&[
    "one_of:CardType.ARTIFACT|CardType.BATTLE|CardType.CREATURE|CardType.ENCHANTMENT|CardType.INSTANT|CardType.KINDRED|CardType.LAND|CardType.PLANESWALKER|CardType.SORCERY",
    "one_of:AttachmentType.AURA|AttachmentType.EQUIPMENT|AttachmentType.FORTIFICATION",
])];

fn attached(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(id)
}

fn add_type(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<CardType> {
    let ct = match cx.args.first().map(|s| s.trim()) {
        Some("CardType.ARTIFACT") => CardType::Artifact,
        Some("CardType.BATTLE") => CardType::Battle,
        Some("CardType.CREATURE") => CardType::Creature,
        Some("CardType.ENCHANTMENT") => CardType::Enchantment,
        Some("CardType.INSTANT") => CardType::Instant,
        Some("CardType.KINDRED") => CardType::Kindred,
        Some("CardType.LAND") => CardType::Land,
        Some("CardType.PLANESWALKER") => CardType::Planeswalker,
        Some("CardType.SORCERY") => CardType::Sorcery,
        _ => return Vec::new(),
    };
    vec![ct]
}
