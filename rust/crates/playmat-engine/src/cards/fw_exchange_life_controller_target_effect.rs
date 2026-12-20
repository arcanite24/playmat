//! `ExchangeLifeControllerTargetEffect`: "exchange life totals with target opponent"
//! (Magus of the Mirror, Mirror Universe).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExchangeLifeControllerTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else { return Some(()) };
    let (mine, theirs) = (game.player(you).life, game.player(target).life);
    if mine != theirs {
        set_life(game, you, theirs);
        set_life(game, target, mine);
    }
    Some(())
}

/// `PlayerImpl.setLife`: a gain or a loss of the difference.
fn set_life(game: &mut Game, p: Seat, to: i32) {
    let life = game.player(p).life;
    if to > life {
        gain_life(game, p, to - life);
    } else if to < life {
        lose_life(game, p, life - to);
    }
}
