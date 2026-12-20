//! Riders of Gavony: "Vigilance. As Riders of Gavony enters, choose a creature type.
//! Human creatures you control have protection from creatures of the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "RidersOfGavony.RidersOfGavonyGainAbilityControlledEffect",
    is_controlled_human,
    Layer::Ability(protection_from_chosen_type),
)];

/// Matches Human creatures you control while Riders of Gavony is on the battlefield with a chosen creature type.
fn is_controlled_human(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(cx.source).chosen_type.is_some()
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && game.has_subtype(id, "Human")
}

/// Grants protection from creatures of the chosen subtype.
fn protection_from_chosen_type(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(chosen) = game.obj(cx.source).chosen_type.clone() else {
        return Vec::new();
    };
    vec![AbilityDef::ProtectionAbility {
        filter: Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Subtype { s: chosen }]),
        permanent_only: false,
    }]
}
