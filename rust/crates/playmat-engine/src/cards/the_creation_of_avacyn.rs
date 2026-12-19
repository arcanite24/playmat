//! The Creation of Avacyn:
//! "I - Search your library for a card, exile it face down, then shuffle.
//! II - Turn the exiled card face up. If it's a creature card, you lose life equal to its mana value.
//! III - You may put the exiled card onto the battlefield if it's a creature card. If you don't put it onto the
//! battlefield, put it into its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheCreationOfAvacyn.TheCreationOfAvacynOneEffect", chapter_one),
    Handler::effect("TheCreationOfAvacyn.TheCreationOfAvacynTwoEffect", chapter_two),
    Handler::effect("TheCreationOfAvacyn.TheCreationOfAvacynThreeEffect", chapter_three),
];

/// Chapter I: searches your library for a card, exiles it face down linked to this Saga, then shuffles.
fn chapter_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let found = search_library(game, d, you, &Filter::default(), 1, 1, src)?;
    if let Some(&card) = found.first() {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.face_down = true;
            o.exiled_face_down = true;
            o.exiled_with = Some((src, src_zcc));
            game.exiled_for_source.push((src, src_zcc, card));
        }
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    Some(())
}

/// Chapter II: turns all cards exiled with this Saga face up; if at least one is a creature card, you lose life equal
/// to the combined mana value of those exiled cards.
fn chapter_two(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let exiled = linked_exiled(game, cx.source_id(), cx.source.1);
    if exiled.is_empty() {
        return Some(());
    }
    let mut has_creature = false;
    let mut total_mv = 0i32;
    for card in exiled {
        let o = game.obj_mut(card);
        o.face_down = false;
        o.exiled_face_down = false;
        has_creature |= game.has_type(card, CardType::Creature);
        total_mv += game.obj(card).def.mana_value() as i32;
    }
    if has_creature && total_mv > 0 {
        lose_life(game, you, total_mv);
    }
    Some(())
}

/// Chapter III: if at least one card exiled with this Saga is a creature card, you may put all permanent cards among
/// them onto the battlefield under your control; then put any remaining exiled cards into their owners' hands.
fn chapter_three(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let exiled = linked_exiled(game, cx.source_id(), cx.source.1);
    if exiled.is_empty() {
        return Some(());
    }
    let has_creature = exiled.iter().any(|&c| game.has_type(c, CardType::Creature));
    if has_creature && choose_use(game, d, you, "Put the permanent in play?")? {
        for card in &exiled {
            if game.obj(*card).zone == Zone::Exile && game.obj(*card).def.is_permanent_card() {
                put_onto_battlefield(game, d, *card, you);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    for card in exiled {
        if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}

/// Returns cards still in exile linked to `(src, zcc)` (allowing `z + 1 == zcc` after the Saga left the battlefield).
fn linked_exiled(game: &Game, src: ObjId, zcc: u32) -> Vec<ObjId> {
    let mut cards = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == src && (z == zcc || z + 1 == zcc) && game.obj(c).zone == Zone::Exile && !cards.contains(&c) {
            cards.push(c);
        }
    }
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc))
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    cards
}
