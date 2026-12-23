//! Ricochet Trap: "If an opponent cast a blue spell this turn, you may pay {R} rather than pay this spell's mana
//! cost. Change the target of target spell with a single target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "RicochetTrap.RicochetTrapCondition",
    opponent_cast_blue_spell,
)];

fn opponent_cast_blue_spell(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch
        .spells
        .iter()
        .any(|s| s.caster != you && game.obj(s.card).def.colors.contains(&Color::U))
}
