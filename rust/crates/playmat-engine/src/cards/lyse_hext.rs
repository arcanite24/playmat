//! Lyse Hext: "As long as you've cast two or more noncreature spells this turn, ..."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("LyseHext.LyseHextCondition", holds)];

fn holds(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().filter(|s| s.caster == you && !s.creature).count() >= 2
}
