//! Kaho, Minamo Historian: "When Kaho enters, search your library for up to three instant cards, exile them, then
//! shuffle. {X}, {T}: You may cast a spell with mana value X from among cards exiled with Kaho without paying its
//! mana cost."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KahoMinamoHistorian.KahoMinamoHistorianEffect", search_and_exile)
        .filters(&["filter"]),
    Handler::effect("KahoMinamoHistorian.KahoMinamoHistorianCastEffect", cast_exiled),
];

fn search_and_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let filter = cx.filters.first().cloned().unwrap_or_else(|| Filter(Vec::new()));
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let found = search_library(game, d, you, &filter, 0, 3, src)?;
    for card in found {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some((src, src_zcc));
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

fn cast_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let x = cx.item.x;
    let pool: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.exiled_with == Some((src, src_zcc)) && o.def.mana_value() as i32 == x
        })
        .collect();
    if pool.is_empty() {
        return Some(());
    }
    let chosen = pick_objects(game, d, you, &pool, 0, 1)?;
    if let Some(&card) = chosen.first() {
        super::breaching_dragonstorm::cast_for_free(game, d, you, card, |_, _| true)?;
    }
    Some(())
}
