//! Ward Sliver: "As Ward Sliver enters, choose a color. All Slivers have protection from the chosen color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "WardSliver.WardSliverGainAbilityControlledEffect",
    is_sliver,
    Layer::Ability(protection),
)];

/// Matches all Sliver permanents while Ward Sliver is on the battlefield with a chosen color.
fn is_sliver(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    super::hall_of_triumph::chosen_color(game, cx.source).is_some()
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_subtype(id, "Sliver")
}

/// Grants protection from the color chosen as Ward Sliver entered (layer 6).
fn protection(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    super::hall_of_triumph::chosen_color(game, cx.source)
        .map(|c| vec![AbilityDef::ProtectionFromColorAbility { c }])
        .unwrap_or_default()
}
