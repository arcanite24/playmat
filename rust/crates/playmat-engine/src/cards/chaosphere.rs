//! Chaosphere: "Creatures with flying can block only creatures with flying. Creatures without flying have reach."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "Chaosphere.ChaosphereEffect",
    has_flying,
    &[Restrict::CantBlock(cant_block)],
)];

fn has_flying(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && game.has_ability(id, &AbilityDef::FlyingAbility)
}

fn cant_block(game: &Game, _cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    !game.has_ability(attacker, &AbilityDef::FlyingAbility)
}
