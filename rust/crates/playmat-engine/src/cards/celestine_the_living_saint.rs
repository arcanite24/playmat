//! Celestine, the Living Saint: "At the beginning of your end step, return target creature card with mana value X
//! or less from your graveyard to the battlefield, where X is the amount of life you gained this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "CelestineTheLivingSaint.CelestineTheLivingSaintPredicate",
    mv_le_life_gained,
)];

fn mv_le_life_gained(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    (game.obj(id).def.mana_value() as i32) <= game.player(you).life_gained
}
