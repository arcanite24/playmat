//! Two-Handed Axe: "Whenever equipped creature attacks, double its power until end of turn. Equip {1}{R}"

use super::*;
use crate::state::Boost;

pub const HANDLERS: &[Handler] = &[Handler::effect("TwoHandedAxe.TwoHandedAxeEffect", apply)];

/// Doubles the attacking equipped creature's power until end of turn by giving it +power/+0.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(perm).0;
    if power == 0 {
        return Some(());
    }
    let zcc = game.obj(perm).zcc;
    Arc::make_mut(&mut game.boosts).push(Boost {
        target: perm,
        zcc,
        power,
        toughness: 0,
        until_end_of_turn: true,
        until_turn_of: None,
        noncreature_too: false,
        switch: false,
    });
    Some(())
}
