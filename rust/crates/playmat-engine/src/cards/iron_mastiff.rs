//! Iron Mastiff: "Whenever Iron Mastiff attacks, roll a d20 for each player being attacked and ignore all but the
//! highest roll.
//! 1-9 | Iron Mastiff deals damage equal to its power to you.
//! 10-19 | Iron Mastiff deals damage equal to its power to defending player.
//! 20 | Iron Mastiff deals damage equal to its power to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IronMastiff.IronMastiffEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut defenders: Vec<Seat> = Vec::new();
    for &o in game.battlefield.iter() {
        if let Some(def) = game.obj(o).attacking {
            if !defenders.contains(&def) {
                defenders.push(def);
            }
        }
    }
    let to_roll = defenders.len();
    if to_roll < 1 {
        return Some(());
    }
    let result = (0..to_roll).map(|_| roll_die(game, you, 20, src)).max().unwrap_or(0);
    let power = game.power_toughness(src).0.max(0);
    if (1..=9).contains(&result) {
        deal_damage(game, src, Target::Player(you), power, false);
    } else if (10..=19).contains(&result) {
        if let Some(def) = cx.player(0) {
            deal_damage(game, src, Target::Player(def), power, false);
        }
    } else if result >= 20 {
        for opp in 0..game.seats() {
            if opp != you {
                deal_damage(game, src, Target::Player(opp), power, false);
            }
        }
    }
    Some(())
}
