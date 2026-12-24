//! Dynaheir, Invoker Adept: "You may activate abilities of other creatures you control as though those creatures had
//! haste."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("DynaheirInvokerAdept.DynaheirInvokerAdeptHasteEffect", AsThough::Haste(other_creature))];

fn other_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let object = game.obj(id);
    id != cx.source
        && object.zone == Zone::Battlefield
        && object.controller == cx.controller
        && game.has_type(id, CardType::Creature)
}
