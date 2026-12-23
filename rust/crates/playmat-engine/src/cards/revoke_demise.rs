//! Revoke Demise: "This spell costs {2} less to cast if it targets a creature card with mana value 3 or less."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("RevokeDemise.RevokeDemiseCondition", targets_small_creature)];

fn targets_small_creature(game: &Game, _you: Seat, source: ObjId) -> bool {
    let Some(item) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == source && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    item.targets.iter().flatten().any(|t| {
        let Target::Obj(id) = t else { return false };
        let def = &game.obj(*id).def;
        def.is(CardType::Creature) && def.mana_value() <= 3
    })
}
