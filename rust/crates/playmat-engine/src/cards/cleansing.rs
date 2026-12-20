//! Cleansing: "For each land, destroy that land unless any player pays 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cleansing.CleansingEffect", apply)];

/// For each land on the battlefield, asks each living player in turn order starting from the controller if they want
/// to pay 1 life to prevent destroying it; if no one pays, destroys the land.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = game.seats();
    let order: Vec<Seat> = (0..n).map(|k| (cx.controller() + k) % n).filter(|s| !game.player(*s).lost).collect();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.has_type(*p, CardType::Land))
        .collect();
    for land in lands {
        if game.obj(land).zone != Zone::Battlefield {
            continue;
        }
        let mut paid_life = false;
        for &seat in &order {
            if game.player(seat).life >= 1
                && choose_use(game, d, seat, "Pay 1 life to prevent this?")?
                && pay_cost(game, d, seat, cx.source_id(), &CostDef::PayLifeCost { amount: 1 })
            {
                paid_life = true;
            }
        }
        if !paid_life {
            destroy(game, land);
        }
    }
    Some(())
}
