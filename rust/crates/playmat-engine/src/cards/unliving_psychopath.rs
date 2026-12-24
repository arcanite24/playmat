//! Unliving Psychopath: "{B}: Unliving Psychopath gets +1/-1 until end of turn. {B}, {T}: Destroy target creature
//! with power less than Unliving Psychopath's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "UnlivingPsychopath.UnlivingPsychopathPowerLessThanSourcePredicate",
    power_less_than_source,
)];

/// Matches creatures whose power is strictly less than the source's power (using LKI if source left).
fn power_less_than_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let o = game.obj(src);
    let src_power = if o.zone == Zone::Battlefield {
        game.power_toughness(src).0
    } else if let Some(p) = o.power_lki {
        p
    } else {
        game.power_toughness(src).0
    };
    game.power_toughness(id).0 < src_power
}
