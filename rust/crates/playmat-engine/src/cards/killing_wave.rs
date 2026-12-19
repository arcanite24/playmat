//! Killing Wave: "For each creature, its controller sacrifices it unless they pay X life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KillingWave.KillingWaveEffect", apply)];

/// For each creature in turn order by controller, asks whether to pay X life or sacrifice it, then applies all life
/// loss before sacrificing the chosen creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let you = cx.controller();
    let seats = game.seats();
    let mut sacrifices = Vec::new();
    let mut life_paid = vec![0i32; seats];
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        let player_life = game.player(p).life;
        let mut paid = 0i32;
        for c in creatures {
            let name = game.obj(c).name().to_string();
            let message = format!("Pay {amount} life? If you don't, {name} will be sacrificed.");
            if player_life - amount - paid >= 0 && choose_use(game, d, p, &message)? {
                if log::kept(game) {
                    let line =
                        format!("{} pays {amount} life. They will not sacrifice {name}", log::player(p));
                    log::inform(game, line);
                }
                paid += amount;
            } else {
                if log::kept(game) {
                    let line = format!("{} will sacrifice {name}", log::player(p));
                    log::inform(game, line);
                }
                sacrifices.push(c);
            }
        }
        life_paid[p] = paid;
    }
    let src = cx.source_id();
    for i in 0..seats {
        let p = (you + i) % seats;
        if life_paid[p] > 0 && !game.player(p).lost {
            lose_life_by(game, p, life_paid[p], Some(src), false);
        }
    }
    for c in sacrifices {
        if game.obj(c).zone == Zone::Battlefield {
            sacrifice(game, c);
        }
    }
    Some(())
}
