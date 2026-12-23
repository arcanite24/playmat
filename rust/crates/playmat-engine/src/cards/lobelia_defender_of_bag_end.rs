//! Lobelia, Defender of Bag End: "When Lobelia enters, look at the top card of each opponent's library and exile those
//! cards face down. {T}, Sacrifice an artifact: Choose one -- Until end of turn, you may play a card exiled with
//! Lobelia without paying its mana cost. Or each opponent loses 2 life and you gain 2 life."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LobeliaDefenderOfBagEnd.LobeliaDefenderOfBagEndETBEffect", apply),
    Handler::as_though(
        "LobeliaDefenderOfBagEnd.LobeliaDefenderOfBagEndPlayFromExileEffect",
        AsThough::Play(play_one_free),
    )
    .on_start(snapshot_exiled),
];

/// Looks at the top card of each opponent's library and exiles those cards face down in this permanent's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let mut top_cards = Vec::new();
    for opp in game.opponents_of(you) {
        if let Some(&card) = game.player(opp).library.first() {
            top_cards.push(card);
        }
    }
    if !top_cards.is_empty() {
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: src,
            zcc: src_zcc,
            bare: false,
            cards: top_cards.clone(),
        });
    }
    for card in top_cards {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.exiled_for_source.push((src, src_zcc, card));
            let o = game.obj_mut(card);
            o.face_down = true;
            o.exiled_face_down = true;
            o.exiled_with = Some((src, src_zcc));
        }
    }
    Some(())
}

/// Captures the cards currently exiled with this Lobelia so the permission expires once one is played.
fn snapshot_exiled(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let src = cx.source;
    let src_zcc = game.obj(src).zcc;
    let cards: Vec<(Target, u32)> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, z, c)| {
            if s == src && z == src_zcc && game.obj(c).zone == Zone::Exile {
                Some((Target::Obj(c), game.obj(c).zcc))
            } else {
                None
            }
        })
        .collect();
    Some(cards)
}

fn play_one_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || cx.targets.is_empty() {
        return None;
    }
    let all_still_exiled = cx
        .targets
        .iter()
        .all(|(t, zcc)| matches!(t, Target::Obj(o) if game.obj(*o).zone == Zone::Exile && game.obj(*o).zcc == *zcc));
    if !all_still_exiled {
        return None;
    }
    cx.targets
        .iter()
        .any(|(t, _)| *t == Target::Obj(id))
        .then(|| PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}
