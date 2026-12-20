//! Squall, Gunblade Duelist: "First strike. As Squall enters, choose a number. Whenever one or more creatures attack
//! one of your opponents, if any of those creatures have power or toughness equal to the chosen number, Squall deals
//! damage equal to its power to defending player."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SquallGunbladeDuelist.SquallGunbladeDuelistChooseEffect", apply)];

/// As Squall enters, asks the controller to choose a non-negative number and records it on the permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    let n = loop {
        match ask(game, d, cx.controller(), &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let o = game.obj_mut(id);
    o.marks.retain(|m| !m.starts_with("chosen number "));
    o.marks.push(format!("chosen number {n}"));
    o.add_info("chosen number", &format!("Chosen Number: {n}"));
    if log::kept(game) {
        let line = format!("{}, chosen number: {n}", log::object(game, id));
        log::inform(game, line);
    }
    Some(())
}
