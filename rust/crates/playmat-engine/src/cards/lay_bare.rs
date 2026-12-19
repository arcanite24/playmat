//! Lay Bare: "Counter target spell. Look at its controller's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LayBare.LayBareEffect", apply)];

/// Looks at the countered spell's owner's hand (matching XMage's `target.getOwnerId()` on stack LKI).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(spell)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let owner = game.obj(spell).owner;
    let hand = game.player(owner).hand.clone();
    let zcc = game.obj(cx.source_id()).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: cx.controller(),
        source: cx.source_id(),
        zcc,
        bare: false,
        cards: hand,
    });
    Some(())
}
