//! Roiling Horror: "Roiling Horror's power and toughness are each equal to your life total minus the life total of an
//! opponent with the most life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("RoilingHorror.RoilingHorrorDynamicValue", calculate)];

/// Your life total minus the highest life total among your living opponents (0 if none).
fn calculate(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut opponents_most_life = i32::MIN;
    for seat in 0..game.seats() {
        let p = game.player(seat);
        if seat == you || p.lost {
            continue;
        }
        if p.life > opponents_most_life {
            opponents_most_life = p.life;
        }
    }
    if opponents_most_life == i32::MIN {
        return 0;
    }
    game.player(you).life.saturating_sub(opponents_most_life)
}
