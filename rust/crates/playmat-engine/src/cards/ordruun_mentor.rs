//! Ordruun Mentor: "Whenever you attack a player, target creature that's attacking that player gains first strike until
//! end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("OrdruunMentor.OrdruunMentorPredicate", attacking_player)];

fn attacking_player(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.attacking == Some(game.opponent(you)) && o.attacking_pw.is_none()
}
