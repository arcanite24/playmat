//! Rodolf Duskbringer: "At the beginning of your end step, you may pay {1}{W/B}. When you do, return target
//! creature card with mana value X or less from your graveyard to the battlefield, where X is the amount of life
//! you gained this turn." (`RodolfDuskbringerPredicate`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "RodolfDuskbringer.RodolfDuskbringerPredicate",
    mv_at_most_life_gained,
)];

fn mv_at_most_life_gained(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    game.player(o.owner).life_gained >= o.def.mana_value() as i32
}
