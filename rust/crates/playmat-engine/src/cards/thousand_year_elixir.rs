//! Thousand-Year Elixir: "You may activate abilities of creatures you control as though those creatures had haste.
//! {1}, {T}: Untap target creature."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("ThousandYearElixir.ThousandYearElixirEffect", AsThough::Haste(creatures_you_control))];

fn creatures_you_control(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
}
