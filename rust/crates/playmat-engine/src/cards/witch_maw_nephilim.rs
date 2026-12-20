//! Witch-Maw Nephilim: "Whenever Witch-Maw Nephilim attacks, it gains trample until end of turn if its power is 10 or
//! greater."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WitchMawNephilim.WitchMawNephilimEffect", apply)];

/// Grants trample until end of turn to Witch-Maw Nephilim if its power is 10 or greater.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    if game.power_toughness(src).0 >= 10 {
        grant(game, src, &AbilityDef::TrampleAbility);
    }
    Some(())
}
