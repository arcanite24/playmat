//! Sundering Titan: "When Sundering Titan enters the battlefield or leaves the battlefield, choose a land of each
//! basic land type, then destroy those lands."

use super::*;

const BASIC_LAND_TYPES: [&str; 5] = ["Forest", "Island", "Mountain", "Plains", "Swamp"];

pub const HANDLERS: &[Handler] = &[Handler::effect("SunderingTitan.SunderingTitanDestroyLandEffect", apply)];

/// Chooses one land of each basic land type if one exists on the battlefield, then destroys the chosen lands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut lands: Vec<ObjId> = Vec::new();
    for land_type in BASIC_LAND_TYPES {
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                !game.obj(id).phased_out && game.has_type(id, CardType::Land) && game.has_subtype(id, land_type)
            })
            .collect();
        if possible.is_empty() {
            continue;
        }
        let msg = format!("{land_type} to destroy");
        let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, &msg)?;
        if let Some(&land) = chosen.first() {
            if !lands.contains(&land) {
                lands.push(land);
            }
        }
    }
    if !lands.is_empty() {
        let mut destroyed = 0usize;
        for land in lands {
            if game.obj(land).zone == Zone::Battlefield {
                destroy(game, land);
                if game.obj(land).zone != Zone::Battlefield {
                    destroyed += 1;
                }
            }
        }
        if log::kept(game) {
            let word = if destroyed > 1 { "lands were" } else { "land was" };
            let line = format!("{}: {} {} destroyed", log::object(game, src), destroyed, word);
            log::inform(game, line);
        }
    }
    Some(())
}
