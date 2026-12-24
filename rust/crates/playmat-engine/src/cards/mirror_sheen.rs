//! Mirror Sheen: "{1}{U/R}{U/R}: Copy target instant or sorcery spell that targets you. You may choose new targets
//! for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("MirrorSheen.TargetYouPredicate", targets_you)];

/// True when the spell on the stack targets `you`.
fn targets_you(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.stack
        .iter()
        .rev()
        .find(|i| i.card == id && i.ability.is_none())
        .is_some_and(|i| i.targets.iter().flatten().any(|t| *t == Target::Player(you)))
}
