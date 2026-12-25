//! Emblazoned Golem: "Kicker {X}. Spend only colored mana on X. No more than one mana of each color may be spent
//! this way. If Emblazoned Golem was kicked, it enters with X +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("EmblazonedGolem.EmblazonedGolemKickerValue", kicker_value)];

fn kicker_value(game: &Game, _you: Seat, source: ObjId, x: i32) -> i32 {
    let o = game.obj(source);
    let sunburst = o.spent_colors.iter().filter(|&&k| k > 0).count() as i32;
    let total_paid: i32 = o.spent_colors.iter().sum::<u32>() as i32;
    let cost_reduction = (2 + x - total_paid).max(0);
    (sunburst + cost_reduction).min(x.max(0))
}
