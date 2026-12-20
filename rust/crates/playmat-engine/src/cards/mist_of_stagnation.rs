//! Mist of Stagnation: "At the beginning of each player's upkeep, that player chooses a permanent for each card in
//! their graveyard, then untaps those permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MistOfStagnation.MistOfStagnationEffect", apply)];

/// The active player chooses a permanent for each card in their graveyard and untaps those permanents.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let n = game.player(active).graveyard.len();
    if n == 0 {
        return Some(());
    }
    let perms: Vec<ObjId> = game.battlefield.iter().copied().collect();
    if perms.is_empty() {
        return Some(());
    }
    let count = n.min(perms.len());
    let chosen = choose_cards(game, d, active, &perms, &perms, count, count, "untap")?;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield {
            untap(game.obj_mut(p));
        }
    }
    Some(())
}
