//! Krile Baldesion: "Trace Aether - Whenever you cast a noncreature spell, you may return target creature card with
//! mana value equal to that spell's mana value from your graveyard to your hand. Do this only once each turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("KrileBaldesion.KrileBaldesionPredicate", eq_cast_spell_mv)];

fn spell_mv(game: &Game, spell: ObjId) -> i32 {
    game.watch
        .spells
        .iter()
        .rev()
        .find(|s| s.card == spell)
        .map(|s| s.mv)
        .unwrap_or_else(|| game.obj(spell).def.mana_value() as i32)
}

fn eq_cast_spell_mv(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let target_mv = if game.targeting_trigger {
        let Some(spell) = game.stack.last().and_then(|item| item.cast_spell) else {
            return false;
        };
        spell_mv(game, spell)
    } else if let Some(item) = &game.resolving_item {
        let Some(spell) = item.cast_spell else {
            return false;
        };
        spell_mv(game, spell)
    } else {
        // `target_possible` before `t` is pushed to `game.stack` sees the latest noncreature spell cast by `you`.
        let Some(seen) = game.watch.spells.iter().rev().find(|s| s.caster == you && !s.creature) else {
            return false;
        };
        seen.mv
    };
    game.obj(id).def.mana_value() as i32 == target_mv
}
