//! Lozhan, Dragons' Legacy: "Flying. Whenever you cast an Adventure or Dragon spell, Lozhan, Dragons' Legacy deals
//! damage equal to that spell's mana value to any target that isn't a commander."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "LozhanDragonsLegacy.LozhanDragonsLegacyValue",
    spell_mana_value,
)];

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
