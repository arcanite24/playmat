//! War Room: "{3}, {T}, Pay life equal to the number of colors in your commanders' color identity: Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("WarRoom.WarRoomValue", commander_colors)];

fn commander_colors(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut colors = [false; 5];
    let mut has_commander = false;
    for &id in &game.player(you).commanders {
        let o = game.obj(id);
        if o.is_commander && !o.is_signature_spell {
            let ci = Game::card_color_identity(&o.def);
            for k in 0..5 {
                colors[k] |= ci[k];
            }
            has_commander = true;
        }
    }
    if has_commander { colors.iter().filter(|&&b| b).count() as i32 } else { i32::MAX }
}
