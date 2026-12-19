//! Stadium Vendors: "When Stadium Vendors enters the battlefield, choose a player. That player adds
//! two mana of any one color they choose."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StadiumVendors.StadiumVendorsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players: Vec<Seat> = (0..game.seats()).filter(|s| !game.player(*s).lost).collect();
    if players.is_empty() {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Target { players: players.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if players.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let choices: Vec<String> = names.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose a color.".into(), choices };
    let color_idx = loop {
        match ask(game, d, chosen, &q) {
            Answer::Text(t) => {
                if let Some(i) = names.iter().position(|n| *n == t) {
                    break i;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    game.player_mut(chosen).mana_pool.colored[color_idx] += 2;
    Some(())
}
