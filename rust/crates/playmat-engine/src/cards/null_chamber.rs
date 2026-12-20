//! Null Chamber: "As Null Chamber enters, you and an opponent each choose a card name other than a basic land card
//! name. Spells with the chosen names can't be cast."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NullChamber.NullChamberChooseEffect", apply)];

/// As Null Chamber enters, the controller chooses an opponent, then both choose a card name other than a basic land
/// card name. Stores the names in `game.names_chosen` (and the controller's in `chosen_name` on the source).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let source = cx.source_id();
    let opps = game.opponents_of(you);
    let opponent = if opps.is_empty() {
        None
    } else {
        let q = Query::Target { players: opps, objs: Vec::new(), required: true };
        let picked = loop {
            match ask(game, d, you, &q) {
                Answer::Player(p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        Some(picked)
    };
    let name_q = Query::Choice {
        message: "Choose a card name other than a basic land card name".into(),
        choices: Vec::new(),
    };
    let ctrl_name = loop {
        match ask(game, d, you, &name_q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    game.names_chosen.push((source, ctrl_name.clone()));
    if matches!(game.obj(source).zone, Zone::Battlefield | Zone::Stack) {
        game.obj_mut(source).chosen_name = Some(ctrl_name);
    }
    if let Some(opp) = opponent {
        let opp_name = loop {
            match ask(game, d, opp, &name_q) {
                Answer::Text(t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        game.names_chosen.push((source, opp_name));
    }
    Some(())
}
