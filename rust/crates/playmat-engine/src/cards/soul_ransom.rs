//! Soul Ransom: "Enchant creature. You control enchanted creature. Discard two cards: Soul Ransom's controller
//! sacrifices it, then draws two cards. Only any opponent may activate this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulRansom.SoulRansomEffect", apply)];

/// Soul Ransom's controller sacrifices it (if it is still on the battlefield), then draws two cards.
/// Note: if Soul Ransom already left the battlefield before resolution, `state.rs` does not retain an
/// `lki_controller`, so `game.obj(src).controller` falls back to its owner.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let controller = game.obj(src).controller;
    if cx.source_on_battlefield(game) {
        sacrifice(game, src);
    }
    draw(game, controller, 2);
    Some(())
}
