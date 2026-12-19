//! Access Denied: "Counter target spell. Create X 1/1 colorless Thopter artifact creature tokens with flying, where X
//! is that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AccessDenied.AccessDeniedEffect", apply).tokens(&["ThopterColorlessToken"])];

/// Reads the target spell's mana value (including its X) on the stack, counters it, then creates that many Thopters
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(x) = game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none()).map(|i| i.x) else {
        return Some(());
    };
    let mv = {
        let c = game.obj(spell).def.printed();
        c.mana_value() as i32 + x * c.x as i32
    };
    cx.run(game, d, &[EffectDef::CounterTargetEffect]);
    if d.stopped() {
        return None;
    }
    if mv > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], mv);
    }
    (!d.stopped()).then_some(())
}
