//! Assault Intercessor: "Chainsword - Whenever a creature an opponent controls dies, that player loses 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AssaultIntercessor.AssaultIntercessorEffect", apply)];

/// `getValue("creatureDied")`'s controller (as it died) loses 2 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_, controller)) = cx.item.died else { return Some(()) };
    lose_life(game, controller, 2);
    Some(())
}
