//! Draining Whelk: "When Draining Whelk enters, counter target spell. Put X +1/+1 counters on Draining Whelk,
//! where X is that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrainingWhelk.DrainingWhelkEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let mv = game.obj(spell).def.mana_value() as i32;
    cx.run_on(game, d, &[EffectDef::CounterTargetEffect], vec![Target::Obj(spell)]);
    if d.stopped() {
        return None;
    }
    if mv > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", mv, Some(cx.controller()));
    }
    Some(())
}
