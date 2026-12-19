//! Archangel of Strife: "As Archangel of Strife enters, each player chooses war or peace. Creatures controlled by
//! players who chose war get +3/+0. Creatures controlled by players who chose peace get +0/+3."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ArchangelOfStrife.ArchangelOfStrifeChooseEffect", apply),
    Handler::continuous("ArchangelOfStrife.ArchangelOfStrifeWarEffect", affects_war, Layer::ModifyPt(boost_war)),
    Handler::continuous("ArchangelOfStrife.ArchangelOfStrifePeaceEffect", affects_peace, Layer::ModifyPt(boost_peace)),
];

/// Each player in turn order starting with the controller chooses "war" or "peace", recorded on this permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_name = log::object(game, src);
    let seats = game.seats();
    let choices = vec!["war".to_string(), "peace".to_string()];
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let q = Query::Choice { message: "Select war or peace".into(), choices: choices.clone() };
        let choice = loop {
            match ask(game, d, p, &q) {
                Answer::Text(t) if t == "war" || t == "peace" => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        let p_name = log::player(p);
        if log::kept(game) {
            log::inform(game, format!("{src_name}: {p_name} has chosen {choice}"));
        }
        game.obj_mut(src).add_info(&format!("_{p}_modeChoice"), &format!("{p_name} chose: {choice}"));
    }
    Some(())
}

fn chose_mode(game: &Game, source: ObjId, seat: Seat, mode: &str) -> bool {
    let key = format!("_{seat}_modeChoice");
    let suffix = format!("chose: {mode}</font>");
    game.obj(source).info.iter().any(|(k, v)| k == &key && v.ends_with(&suffix))
}

fn affects_war(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && chose_mode(game, cx.source, game.obj(id).controller, "war")
}

fn boost_war(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (3, 0)
}

fn affects_peace(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && chose_mode(game, cx.source, game.obj(id).controller, "peace")
}

fn boost_peace(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (0, 3)
}
