//! Bellowing Mauler: "At the beginning of your end step, each player loses 4 life unless they sacrifice a nontoken
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BellowingMauler.BellowingMaulerEffect", apply)];

/// Each living player in turn order starting with the controller may sacrifice a nontoken creature; otherwise they
/// lose 4 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                let obj = game.obj(o);
                !obj.phased_out && obj.controller == p && game.has_type(o, CardType::Creature) && !obj.token
            })
            .collect();
        let mut sacrificed = false;
        if !possible.is_empty() && choose_use(game, d, p, "Sacrifice a nontoken creature or lose 4 life?")? {
            let chosen =
                choose_cards_rounds_rule(game, d, p, &possible, 1, 1, "sacrifice a nontoken creature")?;
            if let Some(&o) = chosen.first() {
                if game.obj(o).zone == Zone::Battlefield && !game.obj(o).phased_out {
                    let zcc = game.obj(o).zcc;
                    sacrifice(game, o);
                    sacrificed = game.obj(o).zone != Zone::Battlefield || game.obj(o).zcc != zcc;
                }
            }
        }
        if !sacrificed {
            lose_life(game, p, 4);
        }
    }
    Some(())
}
