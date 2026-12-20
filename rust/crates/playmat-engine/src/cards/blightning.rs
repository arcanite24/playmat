//! Blightning: "Blightning deals 3 damage to target player or planeswalker. That player or that planeswalker's
//! controller discards two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Blightning.BlightningEffect", apply)];

/// Makes the target player (or the target planeswalker's controller, using LKI if it already left) discard two cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let player = cx.player(0).or_else(|| {
        cx.obj(0)
            .or_else(|| match cx.item.targets.first().and_then(|ts| ts.first()) {
                Some(Target::Obj(o)) => Some(*o),
                _ => None,
            })
            .map(|o| game.obj(o).controller)
    });
    let Some(p) = player else { return Some(()) };
    discard(game, d, p, 2);
    if d.stopped() {
        return None;
    }
    Some(())
}
