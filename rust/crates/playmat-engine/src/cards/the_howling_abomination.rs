//! The Howling Abomination: "Haste. Rolling Attack -- The Howling Abomination has trample as long as you've cast
//! three or more spells this turn. Electric Thunder -- Whenever The Howling Abomination becomes the target of a
//! spell, it gets +2/+2 until end of turn and deals 2 damage to each opponent."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("TheHowlingAbomination.TheHowlingAbominationCondition", cond)];

fn cond(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.watch.spells.iter().filter(|s| s.caster == you).count() >= 3
}
