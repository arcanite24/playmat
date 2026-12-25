//! False Orders: "Cast this spell only during the declare blockers step. Remove target creature defending player
//! controls from combat. Creatures it was blocking that had become blocked by only that creature this combat become
//! unblocked. You may have it block an attacking creature of your choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FalseOrders.FalseOrdersUnblockEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(blocker) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(blocker).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let blocker_controller = game.obj(blocker).controller;
    let was_blocking = std::mem::take(&mut game.obj_mut(blocker).blocking);
    {
        let o = game.obj_mut(blocker);
        o.attacking = None;
        o.attacking_pw = None;
        o.blocks = 0;
        o.blocked_by.clear();
    }
    for atk in was_blocking {
        if game.obj(atk).zone == Zone::Battlefield {
            let a = game.obj_mut(atk);
            a.blocked_by.retain(|&b| b != blocker);
            if a.blocked_by.is_empty() {
                a.blocked = false;
            }
        }
    }
    if !game.has_type(blocker, CardType::Creature) {
        return Some(());
    }
    if !choose_use(game, d, you, &format!("Have {} block an attacking creature?", game.obj(blocker).name()))? {
        return Some(());
    }
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.attacking == Some(blocker_controller) && game.has_type(id, CardType::Creature)
        })
        .collect();
    if attackers.is_empty() {
        return Some(());
    }
    // `FalseOrders.java` calls `controller.chooseTarget(outcome, target, source, game)` directly, bypassing
    // `TargetImpl.tryToAutoChoose`.
    let prev = game.player(you).auto_target_off;
    game.player_mut(you).auto_target_off = true;
    let chosen = choose_cards(game, d, you, &attackers, &attackers, 1, 1, "an attacking creature to block");
    game.player_mut(you).auto_target_off = prev;
    let chosen = chosen?;
    if let Some(&atk) = chosen.first() {
        if game.obj(atk).zone == Zone::Battlefield && game.obj(blocker).zone == Zone::Battlefield {
            let b = game.obj_mut(blocker);
            b.blocking.push(atk);
            b.blocks += 1;
            let a = game.obj_mut(atk);
            if !a.blocked_by.contains(&blocker) {
                a.blocked_by.push(blocker);
            }
            a.blocked = true;
        }
    }
    Some(())
}
