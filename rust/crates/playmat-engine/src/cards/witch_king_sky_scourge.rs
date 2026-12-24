//! Witch-king, Sky Scourge: "Flying. Whenever you attack with one or more Wraiths, exile the top X cards of your
//! library, where X is their total power. You may play those cards this turn. Undying."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("WitchKingSkyScourge.TotalTargetsPowerValue", total_targets_power)];

/// Sums the power of the permanent targets on the resolving trigger.
fn total_targets_power(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(targets) = game.resolving_item.as_ref().and_then(|i| i.targets.first()) else {
        return 0;
    };
    targets
        .iter()
        .filter_map(|t| match t {
            Target::Obj(o) if game.obj(*o).zone == Zone::Battlefield => Some(game.power_toughness(*o).0),
            _ => None,
        })
        .sum()
}
