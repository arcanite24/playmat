//! War Report: "You gain life equal to the number of creatures on the battlefield plus the number of artifacts on the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WarReport.WarReportEffect", apply)];

/// Gains life equal to the number of creatures plus the number of artifacts on the battlefield (artifact creatures are
/// counted twice).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut life_to_gain = 0i32;
    for &id in game.battlefield.iter() {
        if game.obj(id).phased_out {
            continue;
        }
        if game.has_type(id, CardType::Creature) {
            life_to_gain += 1;
        }
        if game.has_type(id, CardType::Artifact) {
            life_to_gain += 1;
        }
    }
    gain_life(game, cx.controller(), life_to_gain);
    Some(())
}
