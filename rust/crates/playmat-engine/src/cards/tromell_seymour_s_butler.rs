//! Tromell, Seymour's Butler: "{1}, {T}: Proliferate X times, where X is the number of nontoken creatures you control
//! that entered this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TromellSeymoursButler.TromellSeymoursButlerEffect", apply)];

/// Proliferates once for each nontoken creature the controller controls that entered the battlefield this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let turn = game.turn;
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && o.controller == you
                && !o.token
                && o.entered_turn == turn
                && game.has_type(id, CardType::Creature)
        })
        .count();
    if count == 0 {
        return Some(());
    }
    for _ in 0..count {
        if !proliferate(game, d, you) {
            return None;
        }
    }
    Some(())
}
