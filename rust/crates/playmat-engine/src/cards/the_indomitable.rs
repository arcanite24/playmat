//! The Indomitable: "Trample. Crew 3. Whenever a creature you control deals combat damage to a player, draw a card.
//! You may cast The Indomitable from your graveyard as long as you control three or more tapped Pirates and/or
//! Vehicles."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("TheIndomitable.TheIndomitableCastEffect", AsThough::Play(play)).in_any_zone()];

fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if id != cx.source || o.owner != seat || o.zone != Zone::Graveyard {
        return None;
    }
    let n = game
        .battlefield
        .iter()
        .filter(|&&p| {
            let po = game.obj(p);
            po.controller == seat
                && po.tapped
                && (game.has_subtype(p, "Pirate") || game.has_subtype(p, "Vehicle"))
        })
        .count();
    (n >= 3).then(PlayWay::default)
}
