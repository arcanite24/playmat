//! Planetary Annihilation: "Each player chooses six lands they control, then sacrifices the rest. Planetary
//! Annihilation deals 6 damage to each creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlanetaryAnnihilation.PlanetaryAnnihilationEffect", apply)];

/// Each player chooses six lands they control, then all other lands are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut to_save: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| game.obj(*id).controller == p && game.has_type(*id, CardType::Land))
            .collect();
        if lands.len() <= 6 {
            to_save.extend(lands);
            continue;
        }
        let chosen = choose_cards(game, d, p, &lands, &lands, 6, 6, "six lands you control (you will sacrifice the rest)")?;
        to_save.extend(chosen);
    }
    let all_lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.has_type(*id, CardType::Land))
        .collect();
    for land in all_lands {
        if !to_save.contains(&land) && game.obj(land).zone == Zone::Battlefield {
            sacrifice(game, land);
        }
    }
    Some(())
}
