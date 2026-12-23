//! Winter's Rest: "Enchant creature. When Winter's Rest enters the battlefield, tap enchanted creature. As long as
//! you control another snow permanent, enchanted creature doesn't untap during its controller's untap step."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("WintersRest.WintersRestEffect", Rule::CantUntap(applies))];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.step == Some(Step::Untap)
        && game.active == Some(o.controller)
        && o.zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
        && game.battlefield.iter().any(|&p| {
            p != cx.source
                && !game.obj(p).phased_out
                && game.obj(p).controller == cx.controller
                && game.has_supertype(p, "SNOW")
        })
}
