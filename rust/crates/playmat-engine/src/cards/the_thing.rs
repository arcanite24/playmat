//! The Thing: "Whenever The Thing attacks, you may pay {R}{G}{W}{U}. When you do, double the number of each kind of
//! counter on any number of target permanents you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheThing.TheThingEffect", apply)];

/// Doubles the number of each kind of counter on every targeted permanent still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for p in cx.objs(0) {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let counters = game.obj(p).counters.clone();
        for (name, count) in counters {
            if count > 0 {
                add_counters_by(game, p, &name, count, Some(you));
            }
        }
    }
    Some(())
}
