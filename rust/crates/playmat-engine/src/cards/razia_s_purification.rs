//! Razia's Purification: "Each player chooses three permanents they control, then sacrifices the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RaziasPurification.RaziasPurificationEffect", apply)];

/// Each player in turn order chooses up to three permanents they control (one at a time, matching Java), then all
/// unchosen permanents on the battlefield are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut chosen: Vec<ObjId> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        for _ in 0..3 {
            let left: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| game.obj(o).controller == p && !chosen.contains(&o))
                .collect();
            if left.is_empty() {
                break;
            }
            let picked = choose_cards(game, d, p, &left, &left, 1, 1, &rule)?;
            if let Some(&perm) = picked.first() {
                chosen.push(perm);
            } else {
                break;
            }
        }
    }
    let all: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for perm in all {
        if !chosen.contains(&perm) && game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
