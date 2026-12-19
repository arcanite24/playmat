//! Primordial Ooze: "Then you may pay {X}, where X is the number of +1/+1 counters on it. If you don't, tap
//! Primordial Ooze and it deals X damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrimordialOoze.PrimordialOozeEffect", apply)];

/// Offers to pay {X} where X is this creature's +1/+1 counters; otherwise taps it and deals X damage to you.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let counter = game.obj(src).counter("+1/+1").max(0);
    let msg = format!("Pay {{{counter}}} to prevent taking {counter} damage from {}?", log::object(game, src));
    let paid = if choose_use(game, d, you, &msg)? {
        let cost = ManaCost { generic: counter as u32, ..ManaCost::default() };
        pay_mana(game, d, you, &cost)
    } else {
        false
    };
    if !paid {
        tap(game, src);
        if counter > 0 {
            deal_damage(game, src, Target::Player(you), counter, false);
        }
    }
    Some(())
}
