//! Necrodominance: "Skip your draw step. At the beginning of your end step, you may pay any amount of life. If you
//! do, draw that many cards. Your maximum hand size is five. If a card or token would be put into your graveyard
//! from anywhere, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Necrodominance.NecrodominanceEffect", apply)];

/// Lets the controller choose an amount of life between 0 and their current life total, pays it directly (auto-0
/// without prompting when life <= 0), and draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let life = game.player(you).life;
    let pay_amount = if life <= 0 {
        0
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 0, max: life }) {
                Answer::Int(n) if (0..=life).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if !pay_cost(game, d, you, cx.source_id(), &CostDef::PayLifeCost { amount: pay_amount }) {
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    if pay_amount > 0 {
        draw(game, you, pay_amount as usize);
    }
    Some(())
}
