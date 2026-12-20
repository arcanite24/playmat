//! Dromar, the Banisher: "Whenever Dromar deals combat damage to a player, you may pay {2}{U}. If you do, choose a
//! color, then return all creatures of that color to their owners' hands."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("DromarTheBanisher.DromarTheBanisherEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Chooses a color and returns all active creatures that share that color to their owners' hands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(k) = NAMES.iter().position(|n| *n == t) {
                    break k;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let color = Color::ALL[k];
    if log::kept(game) {
        log::inform(game, format!("{} chooses {}.", log::player(you), NAMES[k].to_lowercase()));
    }
    let bounced: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Creature) && game.colors(o).contains(&color))
        .collect();
    for o in bounced {
        if game.obj(o).zone == Zone::Battlefield {
            game.move_to(o, Zone::Hand);
        }
    }
    Some(())
}
