//! Hotheaded Giant: "Haste. Hotheaded Giant enters with two -1/-1 counters on it unless you've cast another red
//! spell this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "HotheadedGiant.HotheadedGiantWatcher.checkSpell",
    no_other_red_spell,
)];

fn no_other_red_spell(game: &Game, you: Seat, source: ObjId) -> bool {
    !game.watch.spells.iter().any(|seen| {
        seen.caster == you && seen.card != source && game.obj(seen.card).def.colors.contains(&Color::R)
    })
}
