//! Breaking Wave: "Simultaneously untap all tapped creatures and tap all untapped creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BreakingWave.BreakingWaveEffect", apply)];

/// Snapshots all creatures on the battlefield, then untaps the tapped ones and taps the untapped ones.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, crate::card::CardType::Creature))
        .collect();
    let (to_untap, to_tap): (Vec<ObjId>, Vec<ObjId>) =
        creatures.into_iter().partition(|&p| game.obj(p).tapped);
    for p in to_untap {
        if game.obj(p).zone == Zone::Battlefield {
            untap_permanent(game, p);
        }
    }
    for p in to_tap {
        if game.obj(p).zone == Zone::Battlefield {
            tap(game, p);
        }
    }
    Some(())
}
