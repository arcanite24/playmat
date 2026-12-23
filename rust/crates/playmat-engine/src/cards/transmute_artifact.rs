//! Transmute Artifact: "Sacrifice an artifact. If you do, search your library for an artifact card. If that card's
//! mana value is less than or equal to the sacrificed artifact's mana value, put it onto the battlefield. If it's
//! greater, you may pay {X}, where X is the difference. If you do, put it onto the battlefield. If you don't, put it
//! into its owner's graveyard. Then shuffle."

use super::*;
use crate::card::{ManaCost, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("TransmuteArtifact.TransmuteArtifactEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Artifact))
        .collect();
    if artifacts.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &artifacts, &artifacts, 1, 1, "artifact to sacrifice")?;
    let Some(&sac) = chosen.first() else {
        return Some(());
    };
    let sac_mv = game.obj(sac).def.mana_value() as i32;
    sacrifice(game, sac);

    if cards::cant_search_library(game, you, you, cx.source_id()) {
        return Some(());
    }
    let limit = cards::search_limit(game, you, you);
    let lib = game.player(you).library.clone();
    let pool: Vec<ObjId> = match limit {
        Some(n) => lib.into_iter().take(n).collect(),
        None => lib,
    };
    let candidates: Vec<ObjId> = pool
        .iter()
        .copied()
        .filter(|&id| game.obj(id).def.is(CardType::Artifact))
        .collect();
    let picked = choose_cards(game, d, you, &pool, &candidates, 0, 1, "artifact card from your library")?;
    if let Some(&card) = picked.first() {
        if game.obj(card).zone == Zone::Library {
            let card_mv = game.obj(card).def.mana_value() as i32;
            let diff = card_mv - sac_mv;
            let to_bf = if diff <= 0 {
                true
            } else {
                let q = Query::YesNo {
                    message: format!("Do you want to pay {{{diff}}} to put it onto the battlefield?"),
                };
                let yes = loop {
                    match ask(game, d, you, &q) {
                        Answer::Bool(b) => break b,
                        Answer::Stop => return None,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                };
                if yes {
                    let cost = ManaCost { generic: diff as u32, ..ManaCost::default() };
                    let paid = pay_mana(game, d, you, &cost);
                    if d.stopped() {
                        return None;
                    }
                    paid
                } else {
                    false
                }
            };
            if to_bf {
                if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
                    return None;
                }
            } else {
                game.move_to(card, Zone::Graveyard);
            }
        }
    }
    let mut rest = game.player(you).library.clone();
    game.rng.shuffle(&mut rest);
    game.player_mut(you).library = rest;
    Some(())
}
