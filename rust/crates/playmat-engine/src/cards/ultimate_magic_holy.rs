//! Ultimate Magic: Holy: "If this spell was cast from exile, prevent all damage that would be dealt to you this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("UltimateMagicHoly.UltimateMagicHolyCondition", cast_from_exile),
];

fn cast_from_exile(game: &Game, _you: Seat, src: ObjId) -> bool {
    let o = game.obj(src);
    o.zone == Zone::Stack && o.cast_from == Some(Zone::Exile)
}
