//! Agitator Ant: "At the beginning of your end step, each player may put two +1/+1 counters on a creature they
//! control. Goad each creature that had counters put on it this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AgitatorAnt.AgitatorAntEffect", apply)];

/// In turn order starting with the controller, each player with a creature may put two +1/+1 counters on a creature
/// they control, which is then goaded until the controller's next turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let seat = (you + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == seat && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        if !choose_use(game, d, seat, "Put two +1/+1 counters on a creature you control?")? {
            continue;
        }
        let picked = choose_cards(game, d, seat, &creatures, &creatures, 0, 1, "creature you control")?;
        let Some(&target) = picked.first() else { continue };
        if game.obj(target).zone != Zone::Battlefield {
            continue;
        }
        let added = add_counters_by(game, target, "+1/+1", 2, Some(seat));
        if added > 0 && game.obj(target).zone == Zone::Battlefield {
            let zcc = game.obj(target).zcc;
            game.goaded.push((target, zcc, you));
        }
    }
    Some(())
}
