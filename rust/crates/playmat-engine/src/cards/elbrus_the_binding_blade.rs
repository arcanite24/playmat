//! Elbrus, the Binding Blade: "Whenever equipped creature deals combat damage to a player, unattach Elbrus, the Binding
//! Blade, then transform it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElbrusTheBindingBlade.ElbrusTheBindingBladeEffect", apply)];

/// Unattaches this Equipment if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) {
        let src = cx.source_id();
        game.obj_mut(src).attached_to = None;
    }
    Some(())
}
