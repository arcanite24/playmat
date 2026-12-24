//! Manaplasm: "Whenever you cast a spell, Manaplasm gets +X/+X until end of turn, where X is that spell's mana
//! value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("Manaplasm.ManaplasmValue", spell_mana_value)];

/// Returns the mana value of the spell that triggered the resolving spell-cast trigger.
fn spell_mana_value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(spell) = game.resolving_item.as_ref().and_then(|i| i.cast_spell) else {
        return 0;
    };
    let o = game.obj(spell);
    let base = o.def.mana_value() as i32;
    let x_paid = game
        .stack
        .iter()
        .find(|it| it.card == spell && it.ability.is_none())
        .map_or(o.cast_x, |it| it.x)
        .max(0);
    base + x_paid * o.def.cost.x as i32
}
