//! Robe of Stars: "Equipped creature gets +0/+3. Astral Projection: {1}{W}: Equipped creature phases out. Equip {1}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RobeOfStars.RobeOfStarsEffect", apply)];

/// Phases out the creature this Equipment is (or last was) attached to.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let attached = if cx.source_on_battlefield(game) {
        game.obj(src).attached_to
    } else {
        game.obj(src).lki_attached_to
    };
    let Some((to, tz)) = attached else { return Some(()) };
    let o = game.obj(to);
    if o.zone == Zone::Battlefield && o.zcc == tz {
        phase_out(game, to);
    }
    Some(())
}
