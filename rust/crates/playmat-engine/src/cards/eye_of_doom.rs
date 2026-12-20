//! Eye of Doom: "When Eye of Doom enters the battlefield, each player chooses a nonland permanent and puts a doom
//! counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EyeOfDoom.EyeOfDoomEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let active = game.active.unwrap_or(cx.controller());
    let seats = game.seats();
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.has_type(p, CardType::Land))
        .collect();
    if pool.is_empty() {
        return Some(());
    }
    let mut chosen: Vec<(Seat, ObjId)> = Vec::new();
    for offset in 0..seats {
        let player = (active + offset) % seats;
        if game.player(player).lost {
            continue;
        }
        let picked = choose_cards(game, d, player, &pool, &pool, 1, 1, "nonland permanent")?;
        if let Some(&perm) = picked.first() {
            if log::kept(game) {
                log::inform(game, format!("{} chooses {}", log::player(player), game.obj(perm).name()));
            }
            chosen.push((player, perm));
        }
    }
    for (player, perm) in chosen {
        if game.obj(perm).zone == Zone::Battlefield {
            add_counters_by(game, perm, "doom", 1, Some(player));
        }
    }
    Some(())
}
