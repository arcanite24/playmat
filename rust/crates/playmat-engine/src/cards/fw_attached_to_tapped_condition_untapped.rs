//! `AttachedToTappedCondition.UNTAPPED`: the permanent the source is attached to is untapped.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AttachedToTappedCondition.UNTAPPED", attached_is_untapped)];

fn attached_is_untapped(game: &Game, _you: Seat, source: ObjId) -> bool {
    let attachment = game.obj(source);
    if attachment.zone != Zone::Battlefield || attachment.phased_out {
        return false;
    }
    let Some((to, zcc)) = attachment.attached_to else {
        return false;
    };
    let attached_to = game.obj(to);
    attached_to.zone == Zone::Battlefield && !attached_to.phased_out && attached_to.zcc == zcc && !attached_to.tapped
}
