//! Oathkeeper, Takeno's Daisho: "Whenever equipped creature dies, return that card to the battlefield under your
//! control if it's a Samurai card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("OathkeeperTakenosDaisho.OathkeeperEquippedSamuraiCondition", attached_is_samurai),
    Handler::effect("OathkeeperTakenosDaisho.OathkeeperExileEquippedEffect", exile_equipped),
];

fn exile_equipped(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let attached = if src.zone == Zone::Battlefield { src.attached_to } else { src.lki_attached_to };
    let Some((id, zcc)) = attached else { return Some(()) };
    if game.obj(id).zone == Zone::Battlefield && game.obj(id).zcc == zcc {
        game.move_to(id, Zone::Exile);
    }
    Some(())
}

fn attached_is_samurai(game: &Game, _you: Seat, source: ObjId) -> bool {
    let src = game.obj(source);
    let attached = if src.zone == Zone::Battlefield { src.attached_to } else { src.lki_attached_to };
    let Some((id, zcc)) = attached else { return false };
    let o = game.obj(id);
    if o.zone == Zone::Battlefield && o.zcc == zcc {
        return game.has_subtype(id, "Samurai");
    }
    if let Some(l) = game.watch.left_battlefield.iter().rev().find(|l| l.id == id && l.zcc == zcc) {
        return l.subtypes.iter().any(|s| s == "Samurai");
    }
    game.has_subtype(id, "Samurai")
}
