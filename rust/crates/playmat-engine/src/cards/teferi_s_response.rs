//! Teferi's Response: "Counter target spell or ability an opponent controls that targets a land you control. If a
//! permanent's ability is countered this way, destroy that permanent. Draw two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TeferisResponse.TeferisResponseEffect", apply)];

/// Counters the targeted spell or ability; if a permanent's ability is countered this way, destroys that permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    if game.obj(target).zone == Zone::Stack {
        if !cant_be_countered(game, target) {
            note_countered(game, target, src, you);
            Arc::make_mut(&mut game.stack)
                .retain(|i| i.card != target || i.ability.is_some() || i.delayed.is_some());
            game.move_to(target, Zone::Graveyard);
        }
    } else if let Some(k) =
        game.stack.iter().rposition(|i| i.card == target && (i.ability.is_some() || i.delayed.is_some()))
    {
        Arc::make_mut(&mut game.stack).remove(k);
        if game.obj(target).zone == Zone::Battlefield {
            destroy(game, target);
        }
    }
    Some(())
}
