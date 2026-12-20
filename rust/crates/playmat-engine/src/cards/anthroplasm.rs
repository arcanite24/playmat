//! Anthroplasm: "{X}, {T}: Remove all +1/+1 counters from this creature and put X +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Anthroplasm.AnthroplasmEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    game.obj_mut(src).counters.retain(|(n, _)| n != "+1/+1");
    let x = cx.item.x.max(0);
    if x > 0 {
        put_counters(game, src, "+1/+1", x, cx.controller());
    }
    Some(())
}
