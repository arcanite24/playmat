//! Keldon Firebombers: "When Keldon Firebombers enters, each player sacrifices all lands they control except for
//! three."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KeldonFirebombers.KeldonFirebombersEffect", apply)];

/// In turn order starting with the controller, each player with more than three lands chooses all but three of them,
/// then all chosen lands are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut to_sac = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Land))
            .collect();
        let amount = lands.len().saturating_sub(3);
        if amount > 0 {
            let chosen = choose_cards(game, d, p, &lands, &lands, amount, amount, &rule)?;
            to_sac.extend(chosen);
        }
    }
    for land in to_sac {
        if game.obj(land).zone == Zone::Battlefield {
            sacrifice(game, land);
        }
    }
    Some(())
}
