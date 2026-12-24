//! Call Forth the Tempest's value is the total mana value of other spells you cast this turn.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("CallForthTheTempest.CallForthTheTempestDynamicValue", other_spells_mana_value)];

fn other_spells_mana_value(game: &Game, you: Seat, source: ObjId, _x: i32) -> i32 {
    game.watch.spells.iter().filter(|spell| spell.caster == you && spell.card != source).map(|spell| spell.mv).sum()
}
