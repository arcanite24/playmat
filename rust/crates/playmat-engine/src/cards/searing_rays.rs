//! Searing Rays: "Choose a color. Searing Rays deals damage to each player equal to the number of creatures of that
//! color that player controls."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("SearingRays.SearingRaysEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Prompts for a color, then deals damage to each player in turn order equal to the number of creatures of that
/// color they control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(idx) = NAMES.iter().position(|n| *n == t) {
                    break idx;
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
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let amount = game
            .battlefield
            .iter()
            .filter(|&&o| {
                game.obj(o).controller == p
                    && game.has_type(o, CardType::Creature)
                    && game.colors(o).contains(&color)
            })
            .count() as i32;
        if amount > 0 {
            deal_damage(game, src, Target::Player(p), amount, false);
        }
    }
    Some(())
}
