//! Hammer Mage: "{X}{R}, {T}, Discard a card: Destroy all artifacts with mana value X or less."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "HammerMage.HammerMagePredicate",
    mv_le_x,
)];

fn mv_le_x(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let x = game
        .stack
        .iter()
        .rev()
        .find(|i| source.is_none_or(|s| i.card == s))
        .map_or(0, |i| i.x);
    (game.obj(id).def.mana_value() as i32) <= x
}
