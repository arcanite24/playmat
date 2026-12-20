//! Synod Sanctum: "{2}, {T}: Exile target permanent you control.
//! {2}, Sacrifice Synod Sanctum: Return all cards exiled with Synod Sanctum to the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SynodSanctum.SynodSanctumEffect", exile_target),
    Handler::effect("SynodSanctum.SynodSanctumEffect2", return_all),
];

/// Exiles the targeted permanent you control, linked to Synod Sanctum's exile zone.
fn exile_target(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile {
        game.obj_mut(perm).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, perm));
    }
    Some(())
}

/// Returns all non-token cards exiled with Synod Sanctum to the battlefield under the controller's control.
fn return_all(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut cards = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src
            && (z == zcc || z + 1 == zcc)
            && game.obj(c).zone == Zone::Exile
            && !game.obj(c).token
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc))
            && !game.obj(c).token
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    if !put_cards(game, d, you, &cards, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
