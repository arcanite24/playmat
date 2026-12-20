//! `SacrificeAttachedCost`: sacrifices the permanent the source attachment is attached to
//! (using LKI attachment if the source has already left the battlefield).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("SacrificeAttachedCost", can_pay, pay)];

fn attached_target(game: &Game, source: ObjId) -> Option<(ObjId, u32)> {
    let attachment = game.obj(source);
    if attachment.zone == Zone::Battlefield {
        attachment.attached_to
    } else {
        attachment.lki_attached_to
    }
}

fn can_sacrifice_attached(game: &Game, seat: Seat, source: ObjId) -> Option<(ObjId, u32)> {
    let (perm, zcc) = attached_target(game, source)?;
    let o = game.obj(perm);
    (o.zone == Zone::Battlefield
        && o.zcc == zcc
        && !o.phased_out
        && o.controller == seat
        && !cant_be_sacrificed(game, perm))
    .then_some((perm, zcc))
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    can_sacrifice_attached(game, cx.seat, cx.source).is_some()
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some((perm, zcc)) = can_sacrifice_attached(game, cx.seat, cx.source) else {
        return Some(false);
    };
    sacrifice(game, perm);
    let o = game.obj(perm);
    Some(o.zone != Zone::Battlefield || o.zcc != zcc)
}
