//! Callous Oppressor: "As Callous Oppressor enters, an opponent chooses a creature type. {T}: Gain control of target
//! creature that isn't of the chosen type for as long as Callous Oppressor remains tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CallousOppressor.CallousOppressorChooseCreatureTypeEffect", apply),
    Handler::predicate("CallousOppressor.CallousOppressorFilter", not_chosen_type),
];

/// Controller chooses an opponent (not targeted), then that opponent chooses a creature type stored on the source.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = (0..game.seats()).filter(|&s| s != you && !game.player(s).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = {
        let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, you, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, opp, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let id = cx.source_id();
    if log::kept(game) {
        let line = format!("{}: {} has chosen {}", log::object(game, id), log::player(opp), chosen);
        log::inform(game, line);
    }
    game.obj_mut(id).add_info("chosen type", &format!("Chosen type: {chosen}"));
    game.obj_mut(id).chosen_type = Some(chosen);
    Some(())
}

/// Matches creatures that do not have the creature type chosen for Callous Oppressor.
fn not_chosen_type(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    if !game.has_type(id, CardType::Creature) {
        return false;
    }
    if let Some(src) = source {
        if let Some(t) = game.obj(src).chosen_type.as_deref() {
            if game.has_subtype(id, t) {
                return false;
            }
        }
    }
    true
}
