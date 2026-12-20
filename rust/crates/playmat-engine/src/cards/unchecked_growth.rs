//! Unchecked Growth: "Target creature gets +4/+4 until end of turn. If it's a Spirit, it gains trample until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "UncheckedGrowth.UncheckedGrowthTrampleEffect",
    targeted_spirit,
    Layer::Ability(trample),
)];

/// Matches the targeted permanent while it remains on the battlefield and is a Spirit.
fn targeted_spirit(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield && game.has_subtype(id, "Spirit")
}

/// Grants trample (layer 6).
fn trample(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::TrampleAbility]
}
