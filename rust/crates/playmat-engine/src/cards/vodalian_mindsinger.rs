//! Vodalian Mindsinger: "Kicker {1}{R} and/or {1}{G}. Vodalian Mindsinger enters the battlefield with two +1/+1
//! counters on it for each time it was kicked. When Vodalian Mindsinger enters the battlefield, gain control of target
//! creature with power less than Vodalian Mindsinger's power for as long as you control Vodalian Mindsinger."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("VodalianMindsinger.VodalianMindsingerPredicate", power_less_than_source)];

/// Whether the target creature's power is strictly less than the source's power (`getSourcePermanentOrLKI`).
fn power_less_than_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let power = if game.obj(src).zone == Zone::Battlefield {
        game.power_toughness(src).0
    } else {
        let Some(p) = game.obj(src).power_lki else { return false };
        p
    };
    power > game.power_toughness(id).0
}
