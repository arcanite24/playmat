//! Sands of Time: "Each player skips their untap step. At the beginning of each player's upkeep, that player
//! simultaneously untaps each tapped artifact, creature, and land they control and taps each untapped artifact,
//! creature, and land they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SandsOfTime.SandsOfTimeEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == player
                && (game.has_type(id, CardType::Artifact)
                    || game.has_type(id, CardType::Creature)
                    || game.has_type(id, CardType::Land))
        })
        .collect();
    for id in perms {
        if game.obj(id).tapped {
            untap(game.obj_mut(id));
        } else {
            tap(game, id);
        }
    }
    Some(())
}
