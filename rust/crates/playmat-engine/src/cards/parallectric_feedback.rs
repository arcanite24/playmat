//! Parallectric Feedback: "Parallectric Feedback deals damage to target spell's controller equal to that spell's mana
//! value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ParallectricFeedback.ParallectricFeedbackEffect", apply)];

/// Deals damage equal to the targeted spell's mana value to that spell's controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(item) = game.stack.iter().find(|i| i.card == spell && i.ability.is_none()) else {
        return Some(());
    };
    let spell_controller = item.controller;
    let mv = game.obj(spell).def.mana_value() as i32;
    deal_damage(game, cx.source_id(), Target::Player(spell_controller), mv, false);
    Some(())
}
