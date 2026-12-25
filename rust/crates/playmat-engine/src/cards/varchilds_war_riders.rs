//! Varchild's War-Riders: "Cumulative upkeep: Put a 1/1 red Survivor creature token onto the battlefield under an
//! opponent's control."

use super::*;
use crate::card::{Color, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "VarchildsWarRiders.OpponentCreateSurvivorTokenCost",
    can_pay,
    pay,
)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    (0..game.seats()).any(|p| p != cx.seat && !game.player(p).lost)
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let opps: Vec<Seat> = (0..game.seats()).filter(|&p| p != cx.seat && !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(false);
    }
    let opp = if opps.len() == 1 {
        opps[0]
    } else {
        let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, cx.seat, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let token = TokenDef {
        name: "Survivor Token".into(),
        class: "SurvivorToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::R],
        subtypes: vec!["Survivor".into()],
        supertypes: Vec::new(),
        power: 1,
        toughness: 1,
        abilities: Vec::new(),
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let token_def = Arc::new(token.card());
    let id = game.create_obj(token_def, opp, Zone::Library);
    let o = game.obj_mut(id);
    o.token = true;
    o.trigger_order = (1 << 32) + id.0 as u64;
    enter_battlefield(game, d, id, opp, false);
    if d.stopped() {
        return None;
    }
    Some(true)
}
