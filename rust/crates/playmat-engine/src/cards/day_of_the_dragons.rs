//! Day of the Dragons: "When this enchantment enters, exile all creatures you control. Then create that many 5/5 red
//! Dragon creature tokens with flying. When this enchantment leaves the battlefield, sacrifice all Dragons you control.
//! Then return the exiled cards to the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DayOfTheDragons.DayOfTheDragonsEntersEffect", enters).tokens(&["Dragon55Token"]),
    Handler::effect("DayOfTheDragons.DayOfTheDragonsLeavesEffect", leaves),
];

/// Exiles all creatures you control linked to this enchantment, then creates that many 5/5 red Dragon tokens.
fn enters(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature) && !game.obj(id).phased_out)
        .collect();
    if to_exile.is_empty() {
        return Some(());
    }
    for &id in &to_exile {
        game.move_to(id, Zone::Exile);
        if game.obj(id).zone == Zone::Exile && !game.obj(id).token {
            game.obj_mut(id).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, id));
        }
    }
    if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, to_exile.len() as i32);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Returns the non-token cards exiled with this enchantment to the battlefield under your control.
fn leaves(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let lookup_zcc = if zcc > 0 && !game.obj(src).token { zcc - 1 } else { zcc };
    let mut cards: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src && z == lookup_zcc && game.obj(c).zone == Zone::Exile && !game.obj(c).token && !cards.contains(&c) {
            cards.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with == Some((src, lookup_zcc)) && !game.obj(c).token && !cards.contains(&c) {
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
