//! Traveler's Cloak: "Enchant creature. As Traveler's Cloak enters, choose a land type. When Traveler's Cloak
//! enters, draw a card. Enchanted creature has landwalk of the chosen type."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "TravelersCloak.TravelersCloakGainAbilityAttachedEffect",
        is_enchanted,
        Layer::Ability(landwalk),
    )
    .args(&["filter"]),
    Handler::predicate("TravelersCloak.TravelersCloakChosenSubtypePredicate", always_true),
];

fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(id)
}

fn landwalk(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(chosen) = game.obj(cx.source).chosen_type.clone() else {
        return Vec::new();
    };
    vec![AbilityDef::LandwalkAbility {
        filter: Filter::of(vec![
            Pred::Type { t: CardType::Land },
            Pred::Subtype { s: chosen.clone() },
        ]),
        rule: format!("{chosen}walk"),
    }]
}

fn always_true(_game: &Game, _you: Seat, _source: Option<ObjId>, _id: ObjId) -> bool {
    true
}
