//! Passionate Archaeologist: "Commander creatures you own have 'Whenever you cast a spell from exile, this creature
//! deals damage equal to that spell's mana value to target opponent.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "PassionateArchaeologist.PassionateArchaeologistValue",
    cast_spell_mv,
)];

fn cast_spell_mv(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(spell) = game.resolving_item.as_ref().and_then(|i| i.cast_spell) else {
        return 0;
    };
    let on_stack = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
    if let Some(si) = on_stack {
        let c = &game.obj(spell).def.cost;
        c.mana_value() as i32 + si.x * c.x as i32
    } else {
        let o = game.obj(spell);
        o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
    }
}
