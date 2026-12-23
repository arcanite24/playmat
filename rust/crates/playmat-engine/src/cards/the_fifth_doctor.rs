//! The Fifth Doctor: `TheFifthDoctorPredicate` matches permanents that did not attack this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "TheFifthDoctor.TheFifthDoctorPredicate",
    did_not_attack_this_turn,
)];

fn did_not_attack_this_turn(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    !game.attacked_this_turn.contains(&(id, game.obj(id).zcc))
}
