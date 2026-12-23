//! Midnight Arsonist: "When Midnight Arsonist enters the battlefield, destroy up to X target
//! artifacts without mana abilities, where X is the number of Vampires you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("MidnightArsonist.MidnightArsonistPredicate", pred)];

fn pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let granted = game.granted_abilities(id);
    let lost = game.abilities_lost_at(id).is_some();
    let base: &[AbilityDef] = if lost { &[] } else { &game.obj(id).def.abilities };
    !base
        .iter()
        .chain(granted.iter())
        .any(|a| a.mana().is_some() || matches!(a, AbilityDef::CardManaAbility { .. }))
}
