//! Rousing Refrain: "Add {R} for each card in target opponent's hand. Until end of turn, you don't lose this mana as
//! steps and phases end. Exile Rousing Refrain with three time counters on it. Suspend 3-{1}{R}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RousingRefrain.RousingRefrainEffect", apply)];

/// Adds {R} equal to the number of cards in target opponent's hand; that mana stays through steps and phases until
/// end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let n = game.player(opp).hand.len() as u32;
    if n == 0 {
        return Some(());
    }
    let p = game.player_mut(you);
    let r = Color::R.index();
    p.mana_pool.colored[r] += n;
    p.eot_mana.colored[r] += n;
    Some(())
}
