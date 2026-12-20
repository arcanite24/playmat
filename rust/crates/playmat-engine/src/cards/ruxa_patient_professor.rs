//! Ruxa, Patient Professor: "Whenever Ruxa, Patient Professor enters the battlefield or attacks, return target
//! creature card with no abilities from your graveyard to your hand. Creatures you control with no abilities get
//! +1/+1. You may have creatures you control with no abilities assign their combat damage as though they weren't
//! blocked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "RuxaPatientProfessor.RuxaPatientProfessorEffect",
    AsThough::DamageNotBlocked(no_ability_creature),
)];

/// `DAMAGE_NOT_BLOCKED`: a creature you control with no abilities, if you choose yes to the engine's prompt
fn no_ability_creature(game: &Game, cx: &StaticCx, attacker: ObjId) -> Option<bool> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(attacker);
    let no_abilities = o.def.abilities.iter().all(|a| matches!(a, AbilityDef::SpellAbility))
        && game.granted_abilities(attacker).is_empty();
    (o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(attacker, CardType::Creature)
        && no_abilities)
        .then_some(true)
}
