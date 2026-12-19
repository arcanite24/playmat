//! Flameblast Dragon: "Flying. Whenever Flameblast Dragon attacks, you may pay {X}{R}. If you do, Flameblast Dragon
//! deals X damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlameblastDragon.FlameblastDragonEffect", apply)];

/// Asks whether to pay {X}{R}, announces X, pays the mana cost, and if paid deals X damage to the target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let msg = "Pay {X}{R}? If you do, Flameblast Dragon deals X damage to any target";
    if !choose_use(game, d, controller, msg)? {
        return Some(());
    }
    let cost_x = loop {
        match ask(game, d, controller, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let mut cost = ManaCost { generic: cost_x as u32, ..ManaCost::default() };
    cost.colored[Color::R.index()] = 1;
    cost.text = format!("{{{}}}{{R}}", cost_x);
    if pay_mana(game, d, controller, &cost) {
        if let Some(t) = cx.target(0) {
            deal_damage(game, cx.source_id(), t, cost_x, false);
        }
    } else if d.stopped() {
        return None;
    }
    Some(())
}
