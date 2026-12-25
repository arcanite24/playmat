//! Devouring Hellion: "As Devouring Hellion enters the battlefield, you may sacrifice any number of creatures and/or
//! planeswalkers. If you do, it enters with twice that many +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement_d("DevouringHellion.DevourEffect", &[EventType::EntersBattlefield], applies, replace_d)
        .args(&["int", "filter"])
        .in_any_zone()];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source)
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let mult = cx.arg_int(0).unwrap_or(1);
    let you = cx.controller;
    let src = cx.source;
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != src
                && !game.obj(id).phased_out
                && cx.filters.first().is_some_and(|f| game.filter_matches(f, you, Some(src), id))
        })
        .collect();
    if possible.is_empty() {
        return Some(false);
    }
    if !choose_use(game, d, you, "Sacrifice any number of creatures and/or planeswalkers?")? {
        return Some(false);
    }
    let chosen = choose_cards_rounds_rule(
        game,
        d,
        you,
        &possible,
        0,
        possible.len(),
        "sacrifice any number of creatures and/or planeswalkers",
    )?;
    let mut sacrificed = 0i32;
    for id in chosen {
        let zcc = game.obj(id).zcc;
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
            if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc {
                sacrificed += 1;
            }
        }
    }
    if sacrificed > 0 {
        put_counters(game, src, "+1/+1", sacrificed * mult, you);
    }
    Some(false)
}
