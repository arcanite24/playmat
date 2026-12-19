//! Master of the Wild Hunt: "{T}: Tap all untapped Wolf creatures you control. Each Wolf tapped this way deals
//! damage equal to its power to target creature. That creature deals damage equal to its power divided as its
//! controller chooses among any number of those Wolves."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MasterOfTheWildHunt.MasterOfTheWildHuntEffect", apply)];

/// Taps all untapped active Wolf creatures you control, has each deal damage equal to its power to target creature,
/// then lets that creature's controller divide damage equal to its power among those Wolves.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_ctrl = game.obj(target).controller;
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && o.controller == you
                && !o.tapped
                && game.has_type(id, CardType::Creature)
                && game.has_subtype(id, "Wolf")
        })
        .collect();
    let mut wolves = Vec::new();
    for wolf in candidates {
        if game.obj(wolf).zone != Zone::Battlefield {
            continue;
        }
        tap(game, wolf);
        let power = game.power_toughness(wolf).0;
        deal_damage(game, wolf, Target::Obj(target), power, false);
        wolves.push(wolf);
    }
    if wolves.is_empty() {
        return Some(());
    }
    let total = game.power_toughness(target).0.max(0);
    let damages = if wolves.len() == 1 {
        vec![total]
    } else {
        let mut defaults = vec![0i32; wolves.len()];
        defaults[0] = total;
        let bounds = vec![(0, total); wolves.len()];
        multi_amount(game, d, target_ctrl, defaults, bounds, (total, total), (Some(target), wolves.clone()))?
    };
    for (wolf, amt) in wolves.into_iter().zip(damages) {
        if amt > 0 {
            deal_damage(game, target, Target::Obj(wolf), amt, false);
        }
    }
    Some(())
}
