//! Haunting Voyage: "Choose a creature type. Return up to two creature cards of the chosen type from your graveyard to
//! the battlefield. If this spell was foretold, return all creature cards of the chosen type from your graveyard to
//! the battlefield instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HauntingVoyage.HauntingVoyageEffect", apply)];

/// Uses the chosen creature type (asking if the preceding `ChooseCreatureTypeEffect` was not executed on resolution),
/// then returns all matching creature cards from your graveyard if foretold, or up to two otherwise.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let chosen = match game.obj(src).chosen_type.clone() {
        Some(t) => t,
        None => {
            let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
            let t = loop {
                match ask(game, d, you, &q) {
                    Answer::Text(t) => break t,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            game.obj_mut(src).chosen_type = Some(t.clone());
            t
        }
    };
    let foretold = {
        let o = game.obj(src);
        o.zone == Zone::Stack && o.cast_from == Some(Zone::Exile) && o.foretold_turn.is_some()
    };
    let possible: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Creature) && game.has_subtype(*c, &chosen))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let to_return = if foretold {
        possible
    } else {
        choose_cards(game, d, you, &possible, &possible, 0, 2, "creature card of the chosen type")?
    };
    if !to_return.is_empty() && !put_cards(game, d, you, &to_return, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
