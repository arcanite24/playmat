//! Eomer, King of Rohan: "When Eomer enters, target player becomes the monarch. Eomer deals damage equal to its power
//! to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EomerKingOfRohan.EomerKingOfRohanEffect", apply)];

/// Makes the first target player the monarch, then deals damage equal to Eomer's power (using LKI if it left) to the
/// second target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(p) = cx.player(0) {
        set_monarch(game, p);
    }
    let src = cx.source_id();
    let power = if cx.source_on_battlefield(game) {
        game.power_toughness(src).0
    } else {
        cx.item.lki_power.unwrap_or_else(|| game.power_toughness(src).0)
    };
    if power > 0 {
        if let Some(target) = cx.target(1) {
            deal_damage(game, src, target, power, false);
        }
    }
    Some(())
}
