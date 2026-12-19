//! Malfegor: "Flying. When Malfegor enters, discard your hand. Each opponent sacrifices a creature of their choice
//! for each card discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Malfegor.MalfegorEffect", apply)];

/// Discards your hand, then each opponent chooses and sacrifices that many creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand_size = game.player(you).hand.len() as i32;
    if hand_size == 0 {
        return Some(());
    }
    let discarded = discard(game, d, you, hand_size);
    if d.stopped() {
        return None;
    }
    let amount = discarded.len();
    if amount == 0 {
        return Some(());
    }
    let seats = game.seats();
    let opps: Vec<Seat> = (1..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    let mut to_sac: Vec<ObjId> = Vec::new();
    for opp in opps {
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == opp && game.has_type(o, CardType::Creature))
            .collect();
        let n = amount.min(possible.len());
        if n == 0 {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &possible, &possible, n, n, "sacrifice")?;
        to_sac.extend(chosen);
    }
    for o in to_sac {
        if game.obj(o).zone == Zone::Battlefield {
            sacrifice(game, o);
        }
    }
    Some(())
}
