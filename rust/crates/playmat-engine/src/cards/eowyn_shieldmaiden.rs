//! Eowyn, Shieldmaiden: "First strike. At the beginning of combat on your turn, if another Human entered the
//! battlefield under your control this turn, create two 2/2 red Human Knight creature tokens with trample and haste.
//! Then if you control six or more Humans, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("EowynShieldmaiden.EowynShieldmaidenCondition", cond)];

fn cond(game: &Game, you: Seat, src: ObjId) -> bool {
    let src_zcc = game.obj(src).zcc;
    game.watch.entered_permanents.iter().any(|&(id, zcc, ctrl)| {
        ctrl == you && (id, zcc) != (src, src_zcc) && game.has_subtype(id, "Human")
    })
}
