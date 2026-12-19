//! Followed Footsteps: "Enchant creature. At the beginning of your upkeep, create a token that's a copy of enchanted
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FollowedFootsteps.FollowedFootstepsEffect", apply)];

/// Creates a token copy of the enchanted creature (using last-known attachment if the Aura left the battlefield).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let aura = game.obj(cx.source_id());
    let attached = if aura.zone == Zone::Battlefield && aura.zcc == cx.source.1 {
        aura.attached_to
    } else {
        aura.lki_attached_to
    };
    let Some((target, _zcc)) = attached else { return Some(()) };
    token_copy(game, d, target, cx.controller(), None);
    if d.stopped() {
        return None;
    }
    Some(())
}
