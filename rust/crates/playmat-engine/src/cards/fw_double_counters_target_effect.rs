//! `DoubleCountersTargetEffect`: "double the number of each kind of counter on [target]" (or a specific counter
//! type when constructed with a `CounterType`). (Arcade Cabinet, Chief Miles O'Brien, Ferrafor Young Yew)

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DoubleCountersTargetEffect", apply).args(&["counter_type"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for o in cx.objs(0) {
        if game.obj(o).zone != Zone::Battlefield {
            continue;
        }
        if let Some(name) = cx.args.first() {
            let n = game.obj(o).counter(name);
            if n > 0 {
                put_counters(game, o, name, n, you);
            }
        } else {
            let counters: Vec<(String, i32)> = game.obj(o).counters.clone();
            for (name, n) in counters {
                if n > 0 {
                    put_counters(game, o, &name, n, you);
                }
            }
        }
    }
    Some(())
}
