//! Dense Canopy: "Creatures with flying can block only creatures with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "DenseCanopy.DenseCanopyCantBlockEffect",
    applies,
    &[Restrict::CantBlock(attacker_without_flying)],
)];

fn applies(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && game.has_ability(id, &AbilityDef::FlyingAbility)
}

fn attacker_without_flying(game: &Game, _cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    !game.has_ability(attacker, &AbilityDef::FlyingAbility)
}
