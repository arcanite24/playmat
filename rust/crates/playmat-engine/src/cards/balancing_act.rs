//! Balancing Act: "Each player chooses a number of permanents they control equal to the number of permanents controlled
//! by the player who controls the fewest, then sacrifices the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalancingAct.BalancingActSacrificeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let seats: Vec<Seat> = (0..n).map(|k| (you + k) % n).filter(|&s| !game.player(s).lost).collect();
    let min_perm = seats
        .iter()
        .map(|&p| game.battlefield.iter().filter(|&&o| game.obj(o).controller == p).count())
        .min()
        .unwrap_or(0);
    let mut to_sacrifice = Vec::new();
    for &p in &seats {
        let perms: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|&o| game.obj(o).controller == p).collect();
        let mut to_keep = Vec::new();
        if min_perm > 0 {
            let chosen = choose_cards_rounds(game, d, p, &perms, min_perm, min_perm)?;
            to_keep.extend(chosen);
            for &perm in &perms {
                if to_keep.len() >= min_perm {
                    break;
                }
                if !to_keep.contains(&perm) {
                    to_keep.push(perm);
                }
            }
        }
        for perm in perms {
            if !to_keep.contains(&perm) {
                to_sacrifice.push(perm);
            }
        }
    }
    for perm in to_sacrifice {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
