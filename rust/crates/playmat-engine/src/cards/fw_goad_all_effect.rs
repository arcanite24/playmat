//! GoadAllEffect (static form): `GoadAllEffect(Duration.WhileOnBattlefield, filter, false)`.
//! Matching creatures must attack each combat if able.
//! The 1-arg one-shot `GoadAllEffect(filter)` form is handled natively by `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "GoadAllEffect",
    applies,
    &[Require::MustAttack(must_attack)],
)
.args(&["while_on_battlefield", "filter", "one_of:false"])];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && cx.matches(game, 0, id)
}

fn must_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
