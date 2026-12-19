//! Induce Paranoia: "Counter target spell. If {B} was spent to cast this spell, that spell's controller mills X cards,
//! where X is the spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InduceParanoia.InduceParanoiaEffect", apply)];

/// Counters the target spell (if counterable) and always mills its controller equal to the spell's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let (spell_ctrl, spell_mv) = match game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    {
        Some(si) => {
            let def = game.item_def(si);
            (si.controller, def.cost.mana_value() as i32 + si.x * def.cost.x as i32)
        }
        None => return Some(()),
    };
    if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    if !game.player(spell_ctrl).lost && spell_mv > 0 {
        let top: Vec<ObjId> = game.player(spell_ctrl).library.iter().take(spell_mv as usize).copied().collect();
        note(game, EventKind::Milled, Some(spell_ctrl), None, None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
