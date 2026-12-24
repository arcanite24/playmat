//! Magus of the Arena: "{3}, {T}: Tap target creature you control and target creature of an opponent's choice
//! they control. Those creatures fight each other."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MagusOfTheArena.MagusOfTheArenaEffect", apply).effects(&["new FightTargetsEffect()"]),
];

/// Taps both targeted creatures and then makes them fight each other.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(c0) = cx.obj(0) {
        if game.obj(c0).zone == Zone::Battlefield {
            tap_permanent(game, c0);
        }
    }
    if let Some(c1) = cx.obj(1) {
        if game.obj(c1).zone == Zone::Battlefield {
            tap_permanent(game, c1);
        }
    }
    cx.run(game, d, cx.effects);
    if d.stopped() {
        return None;
    }
    Some(())
}
