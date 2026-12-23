//! Invert Polarity: "Choose target spell, then flip a coin. If you win the flip, gain control of that spell and you
//! may choose new targets for it. If you lose the flip, counter that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "InvertPolarity.InvertPolarityGainControlTargetEffect",
    apply,
)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell_obj) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().position(|i| i.card == spell_obj && i.ability.is_none()) else {
        return Some(());
    };
    Arc::make_mut(&mut game.stack)[at].controller = you;
    if !choose_new_targets(game, d, at, you, false) {
        return None;
    }
    Some(())
}
