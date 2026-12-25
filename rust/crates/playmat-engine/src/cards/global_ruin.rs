//! Global Ruin: "Each player chooses from the lands they control a land of each basic land type, then sacrifices the
//! rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GlobalRuin.GlobalRuinDestroyLandEffect", apply)];

/// Living players in turn order starting from `you` (`getPlayersInRange`).
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|p| !game.player(*p).lost).collect()
}

/// Each player chooses one land they control of each basic land type they have, then all other lands are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut keep: Vec<ObjId> = Vec::new();
    let rule = item_rule(game, cx.item);
    for p in in_range(game, cx.controller()) {
        for sub in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            let possible: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| {
                    !game.obj(o).phased_out
                        && game.obj(o).controller == p
                        && game.has_type(o, CardType::Land)
                        && game.has_subtype(o, sub)
                })
                .collect();
            if possible.is_empty() {
                continue;
            }
            // `GlobalRuin.java` calls `player.chooseTarget(outcome, target, source, game)` directly, bypassing
            // `TargetImpl.tryToAutoChoose`, so even a single land of a basic land type must be prompted.
            let prev = game.player(p).auto_target_off;
            game.player_mut(p).auto_target_off = true;
            let picked = choose_cards(game, d, p, &possible, &possible, 1, 1, &rule);
            game.player_mut(p).auto_target_off = prev;
            let picked = picked?;
            if let Some(&o) = picked.first() {
                if game.obj(o).zone == Zone::Battlefield {
                    keep.push(o);
                }
            }
        }
    }
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Land))
        .collect();
    for land in lands {
        if !keep.contains(&land) {
            sacrifice(game, land);
        }
    }
    Some(())
}
