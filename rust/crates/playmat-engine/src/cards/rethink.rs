//! Rethink: "Counter target spell unless its controller pays {X}, where X is its mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Rethink.RethinkEffect", apply).effects(&["new CounterTargetEffect()"])];

/// Has the target spell's controller pay generic mana equal to its mana value, countering it if they do not.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some((payer, spell_x)) = game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map(|i| (i.controller, i.x))
    else {
        return Some(());
    };
    let mv = {
        let c = game.obj(spell).def.printed();
        c.mana_value() as i32 + spell_x * c.x as i32
    };
    if mv <= 0 {
        return Some(());
    }
    let Ok(cost) = ManaCost::parse(&format!("{{{mv}}}")) else { return Some(()) };
    let paid = pay_mana(game, d, payer, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        cx.run(game, d, &cx.effects[..1]);
    }
    Some(())
}
