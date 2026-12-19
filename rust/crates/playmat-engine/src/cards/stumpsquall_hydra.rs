//! Stumpsquall Hydra: "When Stumpsquall Hydra enters the battlefield, distribute X +1/+1 counters among it and any
//! number of commanders."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StumpsquallHydra.StumpsquallHydraEffect", apply)];

/// Distributes X +1/+1 counters among Stumpsquall Hydra and any number of commanders on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let x = cx.item.x;
    if x < 1 {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id == src || game.obj(id).is_commander)
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let max_targets = (x as usize).min(candidates.len());
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, max_targets, "")?;
    if chosen.is_empty() {
        return Some(());
    }
    let n = chosen.len();
    let amounts = if n == 1 {
        vec![x]
    } else if n as i32 == x {
        vec![1; n]
    } else {
        let mut defaults = vec![1; n];
        defaults[0] += x - n as i32;
        multi_amount(
            game,
            d,
            you,
            defaults,
            vec![(1, x); n],
            (x, x),
            (Some(src), chosen.clone()),
        )?
    };
    for (target, amount) in chosen.into_iter().zip(amounts) {
        if amount > 0 && game.obj(target).zone == Zone::Battlefield {
            add_counters_by(game, target, "+1/+1", amount, Some(you));
        }
    }
    Some(())
}
