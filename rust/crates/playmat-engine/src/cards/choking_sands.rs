//! Choking Sands: "Destroy target non-Swamp land. If that land was nonbasic, Choking Sands deals 2 damage to the
//! land's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChokingSands.ChokingSandsEffect", apply)];

/// Checks last known information (or current state if still on the battlefield) for the target land; if it was
/// nonbasic, deals 2 damage to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let o = game.obj(target);
    let was_basic = if o.zone == Zone::Battlefield {
        game.has_supertype(target, "BASIC")
    } else {
        o.lki_def.as_ref().unwrap_or(&o.def).supertypes.iter().any(|s| s == "BASIC")
    };
    let ctrl = if o.zone == Zone::Battlefield {
        o.controller
    } else {
        let zcc = o.zcc;
        game.watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| l.id == target && l.zcc + 1 == zcc)
            .map(|l| l.controller)
            .unwrap_or(o.controller)
    };
    if !was_basic {
        deal_damage(game, cx.source_id(), Target::Player(ctrl), 2, false);
    }
    Some(())
}
