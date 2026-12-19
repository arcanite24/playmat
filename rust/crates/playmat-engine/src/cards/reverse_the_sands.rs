//! Reverse the Sands: "Redistribute any number of players' life totals."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReverseTheSands.ReverseTheSandsEffect", apply)];

fn players_in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Offers each player's current life total in turn order so the controller reassigns one life total to each player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players = players_in_range(game, you);
    let mut choices: Vec<String> = Vec::with_capacity(players.len());
    for &p in &players {
        let entry = format!("{} life of {}", game.player(p).life, log::player(p));
        if !choices.contains(&entry) {
            choices.push(entry);
        }
    }
    if choices.is_empty() {
        return Some(());
    }
    for p in players {
        if choices.is_empty() {
            break;
        }
        let selected = if choices.len() > 1 {
            let q = Query::Choice {
                message: format!("Which players life should get player {}", log::player(p)),
                choices: choices.clone(),
            };
            loop {
                match ask(game, d, you, &q) {
                    Answer::Text(t) if choices.contains(&t) => break t,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            }
        } else {
            choices[0].clone()
        };
        if let Some(life_str) = selected.split(' ').next() {
            if let Ok(life) = life_str.parse::<i32>() {
                super::set_player_life_source_effect::set_life(game, p, life);
                choices.retain(|c| c != &selected);
                if log::kept(game) {
                    log::inform(game, format!("Player {} life set to {}", log::player(p), life));
                }
            }
        }
    }
    Some(())
}
