//! Orim's Prayer: "Whenever one or more creatures attack you, you gain 1 life for each attacking creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "OrimsPrayer.OrimsPrayerTriggeredAbility",
        "new AttacksYouTriggeredAbility(new OrimsPrayerGainLifeEffect())",
        any_batch,
    ),
    Handler::effect("OrimsPrayer.OrimsPrayerGainLifeEffect", apply),
];

/// `GainLifeEffect(numberAttackingController)` locked in when the creatures attacked you (`AttacksYou` stores them in
/// `targets[0]`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let count = cx.item.targets.first().map_or(0, |g| g.len() as i32);
    if count > 0 {
        gain_life(game, cx.controller(), count);
    }
    Some(())
}
