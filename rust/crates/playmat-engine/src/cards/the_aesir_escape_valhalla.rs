//! The Aesir Escape Valhalla:
//! - I: "Exile a permanent card from your graveyard. You gain life equal to its mana value."
//! - II: "Put a number of +1/+1 counters on target creature you control equal to the mana value of the exiled card."
//! - III: "Return The Aesir Escape Valhalla and the exiled card to their owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheAesirEscapeValhalla.TheAesirEscapeValhallaOneEffect", chapter_one),
    Handler::effect("TheAesirEscapeValhalla.TheAesirEscapeValhallaTwoEffect", chapter_two),
    Handler::effect("TheAesirEscapeValhalla.TheAesirEscapeValhallaThreeEffect", chapter_three),
];

/// Exiles a permanent card from a graveyard (matching XMage's `TargetCardInGraveyard`), links it to this Saga's exile
/// zone, and gains life equal to its mana value.
fn chapter_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut all_gy = Vec::new();
    for p in 0..game.seats() {
        all_gy.extend(game.player(p).graveyard.iter().copied());
    }
    let perms: Vec<ObjId> = all_gy.iter().copied().filter(|&c| game.obj(c).def.is_permanent_card()).collect();
    if perms.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, you, &all_gy, &perms, 1, 1, "exile a permanent card")?;
    let Some(&card) = picked.first() else { return Some(()) };
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
    }
    gain_life(game, you, mv);
    Some(())
}

/// Puts +1/+1 counters on the targeted creature equal to the total mana value of cards exiled with this Saga.
fn chapter_two(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let exiled = exiled_cards(game, cx.source);
    if exiled.is_empty() {
        return Some(());
    }
    let mv: i32 = exiled.iter().map(|&c| game.obj(c).def.mana_value() as i32).sum();
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield && !game.obj(target).phased_out && mv > 0 {
            put_counters(game, target, "+1/+1", mv, you);
        }
    }
    Some(())
}

/// Returns this Saga (if still on the battlefield) and any non-token cards exiled with it to their owners' hands.
fn chapter_three(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let exiled = exiled_cards(game, cx.source);
    if game.obj(src).zone == Zone::Battlefield {
        game.move_to(src, Zone::Hand);
    }
    for c in exiled {
        if game.obj(c).zone == Zone::Exile && !game.obj(c).token {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}

fn exiled_cards(game: &Game, source: (ObjId, u32)) -> Vec<ObjId> {
    let (src, zcc) = source;
    let mut cards = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src && (z == zcc || z + 1 == zcc) && game.obj(c).zone == Zone::Exile && !cards.contains(&c) {
            cards.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc)) && !cards.contains(&c) {
            cards.push(c);
        }
    }
    cards
}
