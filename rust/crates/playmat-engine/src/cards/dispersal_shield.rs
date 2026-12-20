//! Dispersal Shield: "Counter target spell if its mana value is less than or equal to the greatest mana value among
//! permanents you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DispersalShield.DispersalShieldEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let amount = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == controller && !game.obj(*p).phased_out)
        .map(|p| game.obj(p).def.mana_value() as i32)
        .max()
        .unwrap_or(0);
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(stack_item) =
        game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return Some(());
    };
    let c = game.obj(spell).def.printed();
    let mv = c.mana_value() as i32 + stack_item.x * c.x as i32;
    if mv <= amount {
        cx.run(game, d, &[EffectDef::CounterTargetEffect]);
    }
    Some(())
}
