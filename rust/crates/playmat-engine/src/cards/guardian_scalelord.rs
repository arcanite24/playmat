//! Guardian Scalelord: "Whenever this creature attacks, return target nonland permanent card with mana value X or
//! less from your graveyard to the battlefield, where X is this creature's power."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("GuardianScalelord.GuardianScalelordPredicate", mv_at_most_power)];

fn mv_at_most_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    source.is_some_and(|s| game.obj(id).def.mana_value() as i32 <= game.power_toughness(s).0)
}
