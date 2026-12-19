//! Festering Wound: "Enchant creature. At the beginning of your upkeep, you may put an infection counter on Festering
//! Wound. At the beginning of the upkeep of enchanted creature's controller, Festering Wound deals X damage to that
//! player, where X is the number of infection counters on Festering Wound."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FesteringWound.FesteringWoundEffect", apply)];

/// Deals damage equal to the number of infection counters on Festering Wound to enchanted creature's controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let src_obj = game.obj(src);
    let counters = if cx.source_on_battlefield(game) { &src_obj.counters } else { &src_obj.lki_counters };
    let amount: i32 = counters.iter().filter(|(n, _)| n == "infection").map(|(_, k)| *k).sum();
    let player = cx.player(0).or_else(|| game.attached(src).map(|p| game.obj(p).controller));
    if let Some(seat) = player {
        if amount > 0 {
            deal_damage(game, src, Target::Player(seat), amount, false);
        }
    }
    Some(())
}
