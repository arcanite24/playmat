//! Balduvian Warlord: "{T}: Remove target blocking creature from combat. Creatures it was blocking that hadn't
//! become blocked by another creature this combat become unblocked, then it blocks an attacking creature of your
//! choice. Activate this ability only during the declare blockers step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "BalduvianWarlord.BalduvianWarlordUnblockEffect",
    apply,
)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(blocker) = cx.obj(0) else { return Some(()) };
    if game.obj(blocker).zone != Zone::Battlefield {
        return Some(());
    }
    let was_blocking = game.obj(blocker).blocking.clone();
    remove_from_combat(game, blocker);
    for a in was_blocking {
        if game.obj(a).zone == Zone::Battlefield && game.obj(a).attacking.is_some() && game.obj(a).blocked_by.is_empty() {
            game.obj_mut(a).blocked = false;
        }
    }
    if !game.has_type(blocker, CardType::Creature) {
        return Some(());
    }
    let defender = game.obj(blocker).controller;
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.attacking == Some(defender) && game.has_type(id, CardType::Creature)
        })
        .collect();
    if attackers.is_empty() {
        return Some(());
    }
    let chosen = pick_objects(game, d, you, &attackers, 1, 1)?;
    let Some(&attacker) = chosen.first() else {
        return Some(());
    };
    if game.obj(attacker).zone != Zone::Battlefield || game.obj(attacker).attacking.is_none() {
        return Some(());
    }
    let not_yet_blocked = !game.obj(attacker).blocked;
    game.obj_mut(attacker).blocked = true;
    if !game.obj(attacker).blocked_by.contains(&blocker) {
        game.obj_mut(attacker).blocked_by.push(blocker);
    }
    let b = game.obj_mut(blocker);
    b.blocks += 1;
    if !b.blocking.contains(&attacker) {
        b.blocking.push(attacker);
    }
    if not_yet_blocked {
        let mut fired = game.triggers([attacker], |_, _, _, t| matches!(t, Trigger::BecomesBlocked));
        for t in fired.drain(..) {
            game.pending.push(t);
        }
    }
    let mut fired_b = game.triggers([blocker], |_, _, _, t| matches!(t, Trigger::Blocks));
    for t in fired_b.drain(..) {
        game.pending.push(t);
    }
    Some(())
}
