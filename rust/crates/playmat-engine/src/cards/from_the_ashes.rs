//! From the Ashes: "Destroy all nonbasic lands. For each land destroyed this way, its controller may
//! search their library for a basic land card and put it onto the battlefield. Then each player who
//! searched their library this way shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FromTheAshes.FromTheAshesEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = game.seats();
    let mut counts = vec![0usize; n];
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        if game.has_type(p, CardType::Land) && !game.has_supertype(p, "BASIC") {
            let owner_ctrl = game.obj(p).controller;
            let zcc = game.obj(p).zcc;
            destroy_with(game, p, true);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                counts[owner_ctrl] += 1;
            }
        }
    }
    state_based_actions(game);

    let basic_land = crate::card::Filter(vec![
        crate::card::Pred::Supertype { s: "BASIC".into() },
        crate::card::Pred::Type { t: CardType::Land },
    ]);
    let you = cx.controller();
    let src = cx.source_id();
    let mut searched = Vec::new();
    for offset in 0..n {
        let seat = (you + offset) % n;
        let amount = counts[seat];
        if amount == 0 || game.player(seat).lost {
            continue;
        }
        let msg = if amount == 1 {
            "Search your library for a basic land card?".to_string()
        } else {
            format!("Search your library for up to {amount} basic land cards?")
        };
        if !choose_use(game, d, seat, &msg)? {
            continue;
        }
        let found = search_library(game, d, seat, &basic_land, 0, amount, src)?;
        for c in found {
            if game.obj(c).zone == Zone::Library {
                put_onto_battlefield(game, d, c, seat);
                if d.stopped() {
                    return None;
                }
            }
        }
        searched.push(seat);
    }
    state_based_actions(game);
    for seat in searched {
        if !game.player(seat).lost {
            let mut lib = game.player(seat).library.clone();
            game.rng.shuffle(&mut lib);
            game.player_mut(seat).library = lib;
        }
    }
    Some(())
}
