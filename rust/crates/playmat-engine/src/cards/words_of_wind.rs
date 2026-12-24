//! Words of Wind: "{1}: The next time you would draw a card this turn, each player returns a permanent they control
//! to its owner's hand instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "WordsOfWind.WordsOfWindEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard && ev.player == cx.controller && cx.left(game, 1) > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    cx.set_left(game, 0);
    let seats = game.seats();
    for k in 0..seats {
        let p = (cx.controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p)
            .collect();
        if perms.is_empty() {
            continue;
        }
        let chosen = choose_cards(
            game,
            d,
            p,
            &perms,
            &perms,
            1,
            1,
            "return a permanent you control to its owner's hand",
        )?;
        if let Some(&perm) = chosen.first() {
            if game.obj(perm).zone == Zone::Battlefield {
                game.move_to(perm, Zone::Hand);
            }
        }
    }
    Some(true)
}
