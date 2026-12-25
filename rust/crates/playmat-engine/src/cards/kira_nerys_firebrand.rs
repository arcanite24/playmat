//! Kira Nerys, Firebrand: "If a creature you control would enter while you control an attacking creature, instead
//! it enters tapped and attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "KiraNerysFirebrand.KiraNerysFirebrandEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace_d,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    if ev.player != cx.controller || !game.has_type(id, CardType::Creature) {
        return false;
    }
    game.battlefield
        .iter()
        .copied()
        .any(|o| game.obj(o).controller == cx.controller && game.obj(o).attacking.is_some())
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let Some(id) = ev.target else { return Some(false) };
    let opps = game.opponents_of(cx.controller);
    if opps.is_empty() {
        game.obj_mut(id).tapped = true;
        return Some(false);
    }
    let defender = if opps.len() == 1 {
        opps[0]
    } else {
        let q = Query::Target {
            players: opps.clone(),
            objs: Vec::new(),
            required: true,
        };
        loop {
            match ask(game, d, cx.controller, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
        }
    };
    let o = game.obj_mut(id);
    o.tapped = true;
    o.attacking = Some(defender);
    Some(false)
}
