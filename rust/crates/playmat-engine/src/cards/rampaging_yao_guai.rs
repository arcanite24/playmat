//! Rampaging Yao Guai: "When Rampaging Yao Guai enters, destroy any number of target artifacts and/or enchantments
//! with total mana value X or less."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "RampagingYaoGuai.RampagingYaoGuaiTarget",
    "new TargetPermanent(0, Integer.MAX_VALUE, StaticFilters.FILTER_PERMANENT_ARTIFACT_OR_ENCHANTMENT, false)",
    can_target,
)];

/// Total mana value of already-chosen targets plus `id` must be at most X.
fn can_target(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let max_mv = game.obj(src).cast_x.max(0) as u32;
    let mut total = game.obj(id).def.mana_value();
    for t in &game.chosen_before {
        if let Target::Obj(o) = t {
            if *o != id {
                total = total.saturating_add(game.obj(*o).def.mana_value());
            }
        }
    }
    total <= max_mv
}
