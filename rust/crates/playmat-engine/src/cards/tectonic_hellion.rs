//! Tectonic Hellion: "Whenever this creature attacks, each player who controls the most lands sacrifices two lands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TectonicHellion.TectonicHellionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut counts: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    let mut max_lands = 0usize;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| game.obj(*id).controller == p && game.has_type(*id, CardType::Land))
            .collect();
        if lands.len() > max_lands {
            max_lands = lands.len();
        }
        counts.push((p, lands));
    }
    for (p, lands) in counts {
        if lands.len() != max_lands || lands.is_empty() {
            continue;
        }
        let n = 2.min(lands.len());
        let chosen = choose_cards(game, d, p, &lands, &lands, n, n, &rule)?;
        for land in chosen {
            if game.obj(land).zone == Zone::Battlefield {
                sacrifice(game, land);
            }
        }
    }
    Some(())
}
