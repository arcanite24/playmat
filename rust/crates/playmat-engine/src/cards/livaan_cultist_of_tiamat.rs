//! Livaan, Cultist of Tiamat: "Whenever you cast a noncreature spell, target creature gets +X/+0 until end of turn,
//! where X is that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("LivaanCultistOfTiamat.LivaanCultistOfTiamatValue", spell_mv)];

fn spell_mv(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(spell) = game
        .resolving_item
        .as_ref()
        .or(game.checking_item.as_ref())
        .and_then(|item| item.cast_spell)
    else {
        return 0;
    };
    game.watch
        .spells
        .iter()
        .rev()
        .find(|s| s.card == spell)
        .map(|s| s.mv)
        .unwrap_or_else(|| game.obj(spell).def.mana_value() as i32)
}
