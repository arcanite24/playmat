//! Glamer Spinners: "Flash. Flying. When Glamer Spinners enters, attach all Auras enchanting target permanent to
//! another permanent with the same controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GlamerSpinners.GlamerSpinnersEffect", apply)];

/// Moves every Aura attached to the targeted permanent onto another chosen permanent controlled by the same player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let auras: Vec<ObjId> = game
        .attachments(target)
        .filter(|&a| game.obj(a).zone == Zone::Battlefield && game.has_subtype(a, "Aura"))
        .collect();
    if auras.is_empty() {
        return Some(());
    }
    let controller = game.obj(target).controller;
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| p != target && !game.obj(p).phased_out && game.obj(p).controller == controller)
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, cx.controller(), &candidates, &candidates, 1, 1, &rule)?;
    let Some(&dest) = chosen.first() else { return Some(()) };
    if game.obj(dest).zone != Zone::Battlefield {
        return Some(());
    }
    let dest_zcc = game.obj(dest).zcc;
    for aura in auras {
        if game.obj(aura).zone == Zone::Battlefield && game.has_subtype(aura, "Aura") {
            game.attach_to(aura, dest, dest_zcc);
        }
    }
    Some(())
}
