//! T-45 Power Armor: "At the beginning of your upkeep, you may pay {E}. If you do, untap equipped creature, then put
//! your choice of a menace, trample, or lifelink counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("T45PowerArmor.T45PowerArmorEffect", apply)];

/// Untaps the equipped creature, then asks the controller to choose menace, trample, or lifelink and puts a counter
/// of that kind on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let Some((equipped, zcc)) = game.obj(cx.source_id()).attached_to else {
        return Some(());
    };
    if game.obj(equipped).zone != Zone::Battlefield || game.obj(equipped).zcc != zcc {
        return Some(());
    }
    untap(game.obj_mut(equipped));
    let choices = vec!["Menace".to_string(), "Trample".to_string(), "Lifelink".to_string()];
    let q = Query::Choice { message: "Choose menace, trample, or lifelink".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {
                if d.stopped() {
                    return None;
                }
            }
        }
    };
    add_counters_by(game, equipped, &chosen.to_lowercase(), 1, Some(you));
    Some(())
}
