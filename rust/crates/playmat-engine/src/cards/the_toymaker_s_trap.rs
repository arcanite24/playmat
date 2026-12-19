//! The Toymaker's Trap: "At the beginning of your upkeep, secretly choose a number between 1 and 5 that hasn't been
//! chosen. If you do, an opponent guesses which number you chose, then you reveal the number you chose. If they
//! guessed wrong, they lose life equal to the number they guessed and you draw a card. If they guessed right,
//! sacrifice this enchantment."

use super::*;

const MARK_PREFIX: &str = "toymaker_chosen:";
const OPTIONS: &[&str] = &["1", "2", "3", "4", "5"];

pub const HANDLERS: &[Handler] = &[Handler::effect("TheToymakersTrap.TheToymakersTrapEffect", apply)];

/// Asks `seat` to pick one string from `choices`, looping until a valid option is returned or the decider stops.
fn pick_choice(game: &mut Game, d: &mut dyn Decider, seat: Seat, message: &str, choices: &[String]) -> Option<String> {
    let q = Query::Choice { message: message.into(), choices: choices.to_vec() };
    loop {
        match ask(game, d, seat, &q) {
            Answer::Text(t) if choices.contains(&t) => return Some(t),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

/// Runs the secret number guessing game for The Toymaker's Trap, tracking chosen numbers on the permanent via marks.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let already_chosen: Vec<String> = if cx.source_on_battlefield(game) {
        game.obj(src)
            .marks
            .iter()
            .filter_map(|m| m.strip_prefix(MARK_PREFIX).map(str::to_string))
            .collect()
    } else {
        Vec::new()
    };
    let choices: Vec<String> = OPTIONS
        .iter()
        .filter(|&&n| !already_chosen.iter().any(|c| c == n))
        .map(|&n| n.to_string())
        .collect();
    if choices.is_empty() {
        return Some(());
    }
    let number = if choices.len() == 1 {
        choices[0].clone()
    } else {
        pick_choice(game, d, you, "Secretly choose a number which hasn't been chosen", &choices)?
    };
    if log::kept(game) {
        log::inform(game, format!("{} has secretly chosen a number", log::player(you)));
    }
    game.choosing_player = true;
    let chosen_opp = choose_target(game, d, you, &TargetDef::TargetOpponent, Some(src), "", false);
    game.choosing_player = false;
    if d.stopped() {
        return None;
    }
    let Some(Target::Player(opp)) = chosen_opp.and_then(|ts| ts.first().copied()) else {
        return Some(());
    };
    let all_options: Vec<String> = OPTIONS.iter().map(|&n| n.to_string()).collect();
    let guess = pick_choice(game, d, opp, "Guess which number was chosen", &all_options)?;
    if log::kept(game) {
        log::inform(game, format!("{} has guessed {guess}", log::player(opp)));
        log::inform(game, format!("The chosen number was {number}"));
    }
    if cx.source_on_battlefield(game) {
        let mark = format!("{MARK_PREFIX}{number}");
        if !game.obj(src).marks.contains(&mark) {
            game.obj_mut(src).marks.push(mark);
        }
    }
    if number != guess {
        let loss = guess.parse::<i32>().unwrap_or(0);
        if loss > 0 {
            lose_life_by(game, opp, loss, Some(src), false);
        }
        draw(game, you, 1);
    } else if cx.source_on_battlefield(game) {
        sacrifice(game, src);
    }
    Some(())
}
