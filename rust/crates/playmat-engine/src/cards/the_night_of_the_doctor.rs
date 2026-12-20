//! The Night of the Doctor: "II - Return target legendary creature card from your graveyard to the battlefield. Put
//! your choice of a first strike, vigilance, or lifelink counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheNightOfTheDoctor.TheNightOfTheDoctorEffect", apply)];

/// Returns the targeted legendary creature card from your graveyard to the battlefield, then puts your choice of a
/// first strike, vigilance, or lifelink counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let choices = vec!["First strike".to_string(), "Vigilance".to_string(), "Lifelink".to_string()];
    let q = Query::Choice {
        message: "Choose first strike, vigilance, or lifelink counter".into(),
        choices: choices.clone(),
    };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(s) if choices.contains(&s) => break s,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let counter = match chosen.as_str() {
        "First strike" => "first strike",
        "Vigilance" => "vigilance",
        "Lifelink" => "lifelink",
        _ => return Some(()),
    };
    add_counters_by(game, card, counter, 1, Some(you));
    Some(())
}
