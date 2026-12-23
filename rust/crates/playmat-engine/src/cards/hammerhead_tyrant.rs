//! Hammerhead Tyrant: "Flying. Whenever you cast a spell, return up to one target nonland permanent an opponent
//! controls with mana value less than or equal to that spell's mana value to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "HammerheadTyrant.HammerheadTyrantPredicate",
    mv_le_cast_spell,
)];

fn mv_le_cast_spell(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let spell = if game.targeting_trigger {
        game.stack.last().and_then(|item| item.cast_spell)
    } else {
        game.resolving_item.as_ref().and_then(|item| item.cast_spell)
    };
    let Some(spell) = spell else {
        return false;
    };
    let spell_mv = game
        .stack
        .iter()
        .find(|it| it.card == spell && it.ability.is_none())
        .map_or(game.obj(spell).def.mana_value() as i32, |it| {
            game.obj(spell).def.mana_value() as i32 + it.x * game.obj(spell).def.cost.x as i32
        });
    (game.obj(id).def.mana_value() as i32) <= spell_mv
}
