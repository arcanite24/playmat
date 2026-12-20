//! Airtight Alibi: "When Airtight Alibi enters the battlefield, untap enchanted creature. It gains hexproof until
//! end of turn. If it's suspected, it's no longer suspected. Enchanted creature gets +2/+2 and can't become
//! suspected."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AirtightAlibi.AirtightAlibiBecomeSuspectedEffect", apply),
    Handler::replacement(
        "AirtightAlibi.AirtightAlibiReplacementEffect",
        &[EventType::BecomeSuspected],
        cant_suspect_applies,
        cant_suspect_replace,
    ),
];

/// Look up the enchanted permanent from the source (or its last known information if it left the battlefield), and
/// if it is suspected, make it no longer suspected.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let to = if src.zone == Zone::Battlefield && src.zcc == cx.source.1 {
        src.attached_to
    } else {
        src.lki_attached_to
    };
    let Some((o, zcc)) = to else { return Some(()) };
    if game.obj(o).zone == Zone::Battlefield && game.obj(o).zcc == zcc && game.obj(o).suspected() {
        game.obj_mut(o).set_suspected(false);
    }
    Some(())
}

/// Applies when the permanent this Aura is attached to would become suspected.
fn cant_suspect_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield {
        return false;
    }
    let Some((attached, zcc)) = src.attached_to else { return false };
    ev.target == Some(attached) && game.obj(attached).zcc == zcc
}

/// Prevents the enchanted permanent from becoming suspected.
fn cant_suspect_replace(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    true
}
