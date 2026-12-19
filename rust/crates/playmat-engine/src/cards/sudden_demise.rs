//! Sudden Demise: "Choose a color. Sudden Demise deals X damage to each creature of the chosen color."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuddenDemise.SuddenDemiseDamageEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Chooses a color, then deals X damage to each creature of that color on the battlefield.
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
        log::inform(game, format!("{} chooses {}", log::player(you), NAMES[k]));
    }
    let damage = cx.item.x;
    if damage > 0 {
        let targets: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature) && game.colors(p).contains(&color))
            .collect();
        for p in targets {
            deal_damage(game, cx.source_id(), Target::Obj(p), damage, false);
        }
    }
    Some(())
}
