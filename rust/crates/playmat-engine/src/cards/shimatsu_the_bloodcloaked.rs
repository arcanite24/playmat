//! Shimatsu the Bloodcloaked: "As Shimatsu the Bloodcloaked enters, sacrifice any number of permanents. Shimatsu
//! enters with that many +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ShimatsuTheBloodcloaked.ShimatsuTheBloodcloakedEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::EntersBattlefield && ev.target == Some(cx.source)
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let you = cx.controller;
    let src = cx.source;
    let mine: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != src && game.obj(o).controller == you)
        .collect();
    if mine.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards_rounds(game, d, you, &mine, 0, mine.len())?;
    let mut count = 0i32;
    for perm in chosen {
        let o = game.obj(perm);
        if o.zone == Zone::Battlefield && o.controller == you {
            let zcc = o.zcc;
            sacrifice(game, perm);
            let after = game.obj(perm);
            if after.zone != Zone::Battlefield || after.zcc != zcc {
                count += 1;
            }
        }
    }
    if count > 0 {
        add_counters_by(game, src, "+1/+1", count, Some(you));
    }
    Some(false)
}
