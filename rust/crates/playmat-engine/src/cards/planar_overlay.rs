//! Planar Overlay: "Each player chooses a land they control of each basic land type. Return those lands to their
//! owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlanarOverlay.PlanarOverlayEffect", apply)];

const BASIC_LAND_TYPES: &[&str] = &["Forest", "Island", "Mountain", "Plains", "Swamp"];

/// Each player chooses a land they control of each basic land type they have, then all chosen lands return to hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut lands: Vec<ObjId> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        for &land_type in BASIC_LAND_TYPES {
            let candidates: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| {
                    !game.obj(o).phased_out
                        && game.obj(o).controller == p
                        && game.has_type(o, CardType::Land)
                        && game.has_subtype(o, land_type)
                })
                .collect();
            if !candidates.is_empty() {
                // `PlanarOverlay.java` calls `player.chooseTarget(outcome, target, source, game)` directly, bypassing
                // `TargetImpl.tryToAutoChoose`, so even a single basic land must be prompted.
                let prompt = format!("{land_type} to return to hand");
                let prev = game.player(p).auto_target_off;
                game.player_mut(p).auto_target_off = true;
                let picked = choose_cards(game, d, p, &candidates, &candidates, 1, 1, &prompt);
                game.player_mut(p).auto_target_off = prev;
                let picked = picked?;
                if let Some(&land) = picked.first() {
                    if !lands.contains(&land) {
                        lands.push(land);
                    }
                }
            }
        }
    }
    for land in lands {
        if game.obj(land).zone == Zone::Battlefield {
            game.move_to(land, Zone::Hand);
        }
    }
    Some(())
}
