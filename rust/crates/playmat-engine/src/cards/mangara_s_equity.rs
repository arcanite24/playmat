//! Mangara's Equity: "As Mangara's Equity enters, choose black or red."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MangarasEquity.MangarasEquityColorChoiceEffect", apply)];

/// Prompts the controller to choose Black or Red and stores the choice on the entering permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    let choices = vec!["Black".to_string(), "Red".to_string()];
    let q = Query::Choice { message: "Choose a color.".into(), choices };
    let chosen = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) if t == "Black" || t == "Red" => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{}: {} has chosen {}", log::object(game, id), log::player(cx.controller()), chosen));
    }
    let color = if chosen == "Black" { Color::B } else { Color::R };
    let o = game.obj_mut(id);
    o.chosen_color = Some(color);
    o.marks.retain(|m| !m.starts_with("chosen color "));
    o.marks.push(format!("chosen color {chosen}"));
    o.add_info("chosen color", &format!("Chosen color: {chosen}"));
    Some(())
}
