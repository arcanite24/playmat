//! Hourglass of the Lost: "{T}, Remove X time counters from this artifact and exile it: Return each nonland permanent
//! card with mana value X from your graveyard to the battlefield. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("HourglassOfTheLost.HourglassOfTheLostPredicate", mv_equals_x)];

fn mv_equals_x(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    game.obj(id).def.mana_value() as i32 == x
}
