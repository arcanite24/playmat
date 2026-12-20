//! Photon, Mighty Marvel: "Whenever Photon deals combat damage to a player, add that much mana of any one color.
//! Until end of turn, you don't lose this mana as steps and phases end."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhotonMightyMarvel.PhotonMightyMarvelEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Adds mana of a chosen color equal to the combat damage dealt (`cx.item.x`), retained until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.item.x;
    if amount < 1 {
        return Some(());
    }
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Choose a color of mana to add".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(k) = NAMES.iter().position(|n| *n == t) {
                    break k;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let p = game.player_mut(you);
    p.mana_pool.colored[k] += amount as u32;
    p.eot_mana.colored[k] += amount as u32;
    Some(())
}
