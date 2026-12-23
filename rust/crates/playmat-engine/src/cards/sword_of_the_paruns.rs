//! Sword of the Paruns:
//! - "As long as equipped creature is tapped, tapped creatures you control get +2/+0."
//! - "As long as equipped creature is untapped, untapped creatures you control get +0/+2."
//! - "{3}: You may tap or untap equipped creature."
//!
//! (`AttachedToTappedCondition.UNTAPPED` is registered in `fw_attached_to_tapped_condition_untapped.rs`.)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("EquipmentAttachedCondition", is_attached),
    Handler::condition("AttachedToTappedCondition.TAPPED", attached_is_tapped),
    Handler::effect("SwordOfTheParuns.MayTapOrUntapAttachedEffect", may_tap_or_untap),
];

fn is_attached(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.attached(source).is_some()
}

fn attached_is_tapped(game: &Game, _you: Seat, source: ObjId) -> bool {
    let attachment = game.obj(source);
    if attachment.zone != Zone::Battlefield || attachment.phased_out {
        return false;
    }
    let Some((to, zcc)) = attachment.attached_to else {
        return false;
    };
    let attached_to = game.obj(to);
    attached_to.zone == Zone::Battlefield && !attached_to.phased_out && attached_to.zcc == zcc && attached_to.tapped
}

fn may_tap_or_untap(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let attached = game.attached(src).or_else(|| {
        let (to, zcc) = game.obj(src).lki_attached_to?;
        (game.obj(to).zone == Zone::Battlefield && game.obj(to).zcc == zcc).then_some(to)
    })?;
    let you = cx.controller();
    if game.player(you).lost {
        return Some(());
    }
    if game.obj(attached).tapped {
        if choose_use(game, d, you, "Untap equipped creature?")? {
            untap(game.obj_mut(attached));
        }
    } else if choose_use(game, d, you, "Tap equipped creature?")? {
        tap(game, attached);
    }
    Some(())
}
