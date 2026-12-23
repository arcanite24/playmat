//! Katabatic Winds: "Phasing. Creatures with flying can't attack or block, and their activated abilities with {T} in
//! their costs can't be activated."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "KatabaticWinds.KatabaticWindsRestrictionEffect",
        flying_creature,
        &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
    ),
    Handler::rule(
        "KatabaticWinds.KatabaticWindsRuleModifyingEffect",
        Rule::CantActivate(flying_tap_ability),
    ),
];

fn flying_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && !o.phased_out
        && game.has_type(id, CardType::Creature)
        && game.has_ability(id, &AbilityDef::FlyingAbility)
}

fn always_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn always_block(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}

fn flying_tap_ability(game: &Game, _cx: &StaticCx, _seat: Seat, id: ObjId, index: usize) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield
        || !game.has_type(id, CardType::Creature)
        || !game.has_ability(id, &AbilityDef::FlyingAbility)
    {
        return false;
    }
    let Some(ab) = o.def.abilities.get(index) else {
        return false;
    };
    ab.activated().is_some_and(|(_, _, _, cost, _)| cost.iter().any(|c| matches!(c, CostDef::TapSourceCost)))
}
