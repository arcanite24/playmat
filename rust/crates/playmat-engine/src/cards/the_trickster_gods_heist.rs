//! The Trickster-God's Heist: "II - You may exchange control of two target nonbasic, noncreature permanents that
//! share a card type." (`TheTricksterGodsHeistTarget`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "TheTricksterGodsHeist.TheTricksterGodsHeistTarget",
    "new TargetPermanent(2, 2, new FilterPermanent(\"nonbasic, noncreature permanents that share a card type\"), false)",
    nonbasic_noncreature_sharing_type,
)];

const ALL_CARD_TYPES: [CardType; 9] = [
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

fn types_of(game: &Game, id: ObjId) -> Vec<CardType> {
    ALL_CARD_TYPES.iter().copied().filter(|&t| game.has_type(id, t)).collect()
}

fn nonbasic_noncreature_sharing_type(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    if game.obj(id).zone != Zone::Battlefield || game.obj(id).phased_out {
        return false;
    }
    if game.has_supertype(id, "BASIC") || game.has_type(id, CardType::Creature) {
        return false;
    }
    let Some(first) = game.chosen_before.first().and_then(|t| if let Target::Obj(o) = *t { Some(o) } else { None })
    else {
        return true;
    };
    let t1 = types_of(game, first);
    let t2 = types_of(game, id);
    t1.iter().any(|t| t2.contains(t))
}
