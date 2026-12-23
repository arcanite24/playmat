//! Skyship Weatherlight:
//! - "When Skyship Weatherlight enters, search your library for any number of artifact and/or creature cards and exile
//!   them. Then shuffle."
//! - "{4}, {T}: Choose a card at random that was exiled with Skyship Weatherlight. Put that card into its owner's
//!   hand."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SkyshipWeatherlight.SkyshipWeatherlightEffect", exile_from_library),
    Handler::effect("SkyshipWeatherlight.SkyshipWeatherlightEffect2", return_random),
];

fn exile_from_library(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let filter = Filter(vec![Pred::Or {
        xs: vec![
            Pred::Type { t: CardType::Artifact },
            Pred::Type { t: CardType::Creature },
        ],
    }]);
    let chosen = search_library(game, d, you, &filter, 0, usize::MAX, src)?;
    for card in chosen {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                game.obj_mut(card).exiled_with = Some((src, zcc));
                game.exiled_for_source.push((src, zcc, card));
            }
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}

fn return_random(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let exiled: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|&&(s, sz, c)| s == src && sz == zcc && game.obj(c).zone == Zone::Exile)
        .map(|&(_, _, c)| c)
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    let idx = if exiled.len() < 2 { 0 } else { game.rng.next_int_bound(exiled.len() as i32) as usize };
    let card = exiled[idx];
    game.move_to(card, Zone::Hand);
    Some(())
}
