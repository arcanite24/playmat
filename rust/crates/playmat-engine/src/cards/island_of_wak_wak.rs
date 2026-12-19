//! Island of Wak-Wak: "{T}: Target creature with flying has base power 0 until end of turn."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("IslandOfWakWak.IslandOfWakWakEffect", apply)];

/// Matches XMage's `IslandOfWakWak.java` lines 60-61, which passes `(null, StaticValue.get(toughness), EndOfTurn)`
/// to `SetBasePowerToughnessTargetEffect` (leaving power unchanged and setting base toughness to its modified base
/// toughness until end of turn).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let toughness = game.base_power_toughness(target).1;
    let zcc = game.obj(target).zcc;
    let at = game.timestamp();
    game.base_pt_sets.push(crate::state::BasePtSet {
        id: target,
        zcc,
        power: None,
        toughness: Some(Amount::Fixed(toughness)),
        source: cx.source_id(),
        controller: cx.controller(),
        x: cx.item.x,
        at,
        until_eot: true,
    });
    Some(())
}
