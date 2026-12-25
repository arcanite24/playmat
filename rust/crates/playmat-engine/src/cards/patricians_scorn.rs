//! Patrician's Scorn: "If you've cast another white spell this turn, you may cast this spell without paying its mana
//! cost. Destroy all enchantments."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("PatriciansScorn.PatriciansScornCondition", cast_white_spell)];

fn cast_white_spell(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().any(|s| {
        s.caster == you
            && (game.obj(s.card).def.colors.contains(&Color::W) || game.colors(s.card).contains(&Color::W))
    })
}
