//! Necron Overlord: "Relentless March -- {X}, {T}, Tap X untapped artifacts you control: Target opponent loses X
//! life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "NecronOverlord.NecronOverlordTapVariableArtifactCost",
    can_pay,
    pay,
)];

fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let x = game.stack.last().map_or(0, |t| t.x).max(0) as usize;
    if x == 0 {
        return Some(true);
    }
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            !o.phased_out && o.controller == cx.seat && !o.tapped && game.has_type(p, CardType::Artifact)
        })
        .collect();
    if pool.len() < x {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &pool, &pool, x, x, "untapped artifacts you control to tap")?;
    if chosen.len() < x {
        return Some(false);
    }
    for a in chosen {
        if game.obj(a).zone == Zone::Battlefield && !game.obj(a).tapped {
            tap_permanent(game, a);
        }
    }
    Some(true)
}
