//! Omen of Fire: "Return all Islands to their owners' hands. Each player sacrifices a Plains or a white permanent for
//! each white permanent they control."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("OmenOfFire.OmenOfFireEffect", apply)];

/// For each player in turn order starting with the controller, counts their white permanents and has them sacrifice
/// that many Plains or white permanents.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let white_count = game
            .battlefield
            .iter()
            .filter(|&&o| !game.obj(o).phased_out && game.obj(o).controller == p && game.colors(o).contains(&Color::W))
            .count();
        if white_count == 0 {
            continue;
        }
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                !game.obj(o).phased_out
                    && game.obj(o).controller == p
                    && (game.has_subtype(o, "Plains") || game.colors(o).contains(&Color::W))
            })
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let need = white_count.min(candidates.len());
        let chosen = choose_cards(game, d, p, &candidates, &candidates, need, need, &rule)?;
        for o in chosen {
            if game.obj(o).zone == Zone::Battlefield {
                sacrifice(game, o);
            }
        }
    }
    Some(())
}
