//! Psychic Transfer: "If the difference between your life total and target player's life total is 5 or less, exchange
//! life totals with that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PsychicTransfer.PsychicTransferEffect", apply)];

/// Exchanges the controller's and target player's life totals if their difference is 5 or less.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let l1 = game.player(you).life;
    let l2 = game.player(target).life;
    if (l1 - l2).abs() > 5 || l1 == l2 {
        return Some(());
    }
    set_life(game, you, l2);
    set_life(game, target, l1);
    Some(())
}

fn set_life(game: &mut Game, p: Seat, to: i32) {
    let life = game.player(p).life;
    if to > life {
        gain_life(game, p, to - life);
    } else if to < life {
        lose_life(game, p, life - to);
    }
}
