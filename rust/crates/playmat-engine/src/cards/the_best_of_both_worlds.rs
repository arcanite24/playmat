//! The Best of Both Worlds:
//! "I - Assimilate target nonartifact creature an opponent controls.
//! II - Artifact creatures you control get +2/+2 until end of turn.
//! III - Exile the Borg assimilated with this Saga, then return it to the battlefield under its owner's control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheBestOfBothWorlds.TheBestOfBothWorldsEffect", apply)];

/// Exiles each permanent assimilated by this Saga (recorded in `game_watch` by `AssimilateTargetEffect`), then returns
/// those still in exile to the battlefield under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source;
    let to_flicker: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let key = format!("assimilated:{}:{}:{}", src.0 .0, src.1, game.obj(id).zcc);
            game.get_game_watch(&key, id) != 0
        })
        .collect();
    if to_flicker.is_empty() {
        return Some(());
    }
    let mut exiled = Vec::new();
    for id in to_flicker {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
            if game.obj(id).zone == Zone::Exile && !game.obj(id).token {
                exiled.push(id);
            }
        }
    }
    for id in exiled {
        if game.obj(id).zone == Zone::Exile {
            let owner = game.obj(id).owner;
            enter_battlefield(game, d, id, owner, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
