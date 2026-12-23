//! Fix What's Broken: "As an additional cost to cast this spell, pay X life. Return each artifact and creature card
//! with mana value X from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("FixWhatsBroken.FixWhatsBrokenPredicate", mv_equals_x)];

fn mv_equals_x(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    game.obj(id).def.mana_value() as i32 == x
}
