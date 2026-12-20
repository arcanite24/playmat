//! Endrek Sahr, Master Breeder: "Whenever you cast a creature spell, create X 1/1 black Thrull creature tokens, where X
//! is that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("EndrekSahrMasterBreeder.EndrekSahrMasterBreederEffect", apply).tokens(&["ThrullToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cmc = if let Some(spell) = cx.item.cast_spell {
        if let Some(stack_item) =
            game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        {
            let c = game.obj(spell).def.printed();
            c.mana_value() as i32 + stack_item.x * c.x as i32
        } else {
            cx.item.x
        }
    } else if let Some(spell) = cx.obj(0) {
        let c = game.obj(spell).def.printed();
        let x = game
            .stack
            .iter()
            .rev()
            .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
            .map_or(0, |i| i.x);
        c.mana_value() as i32 + x * c.x as i32
    } else {
        return Some(());
    };
    if let Some(tok) = cx.tokens.first().filter(|_| cmc > 0) {
        cx.create_tokens(game, d, tok, cmc);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
