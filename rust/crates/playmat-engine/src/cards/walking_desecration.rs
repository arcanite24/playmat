//! Walking Desecration: "{B}, {T}: Creatures of the creature type of your choice attack this turn if able."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("WalkingDesecration.WalkingDesecrationEffect", apply)];

/// Prompts the controller to choose a creature type, then requires creatures of that type to attack this turn if
/// able.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!("{} chosen type: {}", log::object(game, src), chosen);
        log::inform(game, line);
    }
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Subtype { s: chosen }]);
    let e = EffectDef::AttacksIfAbleAllEffect { filter, this_turn: true };
    game.eot_effects.push((e, you, src));
    Some(())
}
