//! Dovescape: "Whenever a player casts a noncreature spell, counter that spell. That player creates X 1/1 white and
//! blue Bird creature tokens with flying, where X is the spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Dovescape.DovescapeEffect", apply).tokens(&["WhiteBlueBirdToken"])];

/// counters the triggering spell (if still on stack and counterable), then its controller creates MV Bird tokens
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell_id) = cx.item.cast_spell.or_else(|| cx.obj(0)) else { return Some(()) };
    let stack_item = game.stack.iter().rev().find(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none());
    let (spell_ctrl, spell_mv, on_stack) = if let Some(si) = stack_item {
        let cost = &game.obj(spell_id).def.cost;
        (si.controller, cost.mana_value() as i32 + si.x * cost.x as i32, true)
    } else {
        let obj = game.obj(spell_id);
        (obj.controller, obj.def.mana_value() as i32, false)
    };
    if on_stack && !cant_be_countered(game, spell_id) {
        note_countered(game, spell_id, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell_id || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell_id, Zone::Graveyard);
    }
    if spell_mv > 0 {
        let e = EffectDef::CreateTokenEffect {
            token: cx.tokens[0].clone(),
            amount: crate::card::Amount::Fixed(spell_mv),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        cx.run_as(game, d, &[e], spell_ctrl);
    }
    Some(())
}
