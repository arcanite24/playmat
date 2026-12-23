//! Become the Pilot: "Enchanted creature gets +2/+2 and can't be blocked unless it's attacking its owner or a
//! permanent its owner controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "BecomeThePilot.BecomeThePilotCondition",
    cannot_be_blocked,
)];

fn cannot_be_blocked(game: &Game, _you: Seat, source: ObjId) -> bool {
    let Some(attached) = game.attached(source) else {
        return false;
    };
    let o = game.obj(attached);
    let owner = o.owner;
    if let Some((pw, _)) = o.attacking_pw {
        return game.obj(pw).controller != owner;
    }
    match o.attacking {
        None => true,
        Some(defender) => defender != owner,
    }
}
