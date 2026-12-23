//! Gitaxian Anatomist: "When Gitaxian Anatomist enters the battlefield, you may tap it. If you do, proliferate."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("GitaxianAnatomist.GitaxianAnatomistCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let o = game.obj(cx.source);
    o.zone == Zone::Battlefield && !o.tapped
}

/// Taps the source directly without checking `can_tap` (matching XMage's GitaxianAnatomistCost comment, so it works
/// even while summoning sick).
fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let o = game.obj(cx.source);
    if o.zone != Zone::Battlefield || o.tapped {
        return Some(false);
    }
    tap(game, cx.source);
    Some(true)
}
