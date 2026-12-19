//! Return to Dust: "Exile target artifact or enchantment. If you cast this spell during your main phase, you may
//! exile up to one other target artifact or enchantment."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ReturnToDust.ReturnToDustConditionalExileEffect", apply)];

/// Optionally exiles the second targeted artifact or enchantment if it is still a legal target on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(second)) = cx.item.targets.first().and_then(|ts| ts.get(1)).copied() else {
        return Some(());
    };
    let still_legal = cx.legal.first().is_some_and(|ts| ts.contains(&Target::Obj(second)));
    if !still_legal || game.obj(second).zone != Zone::Battlefield {
        return Some(());
    }
    if choose_use(game, d, cx.controller(), "Exile the second permanent?")? {
        game.move_to(second, Zone::Exile);
    }
    Some(())
}
