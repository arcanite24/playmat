//! Wild Dogs: "At the beginning of your upkeep, if a player has more life than each other player, the player with the
//! most life gains control of Wild Dogs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildDogs.WildDogsEffect", apply)];

/// Gives control of Wild Dogs to the player with the strictly highest life total, if different from the current
/// controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let mut new_controller: Option<Seat> = None;
    let mut high_life = i32::MIN;
    let mut tie = false;
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let life = game.player(p).life;
        if life > high_life {
            high_life = life;
            new_controller = Some(p);
            tie = false;
        } else if life == high_life {
            tie = true;
        }
    }
    if let Some(target_controller) = new_controller {
        if !tie && target_controller != you {
            let zcc = game.obj(src).zcc;
            let before = game.obj(src).controller;
            game.control_changes.push(crate::state::ControlChange {
                target: src,
                zcc,
                to: target_controller,
                before,
                until: crate::state::ControlUntil::Forever,
            });
            set_controller(game, src, target_controller);
        }
    }
    Some(())
}
