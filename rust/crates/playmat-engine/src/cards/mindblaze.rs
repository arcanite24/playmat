//! Mindblaze: "Choose a nonland card name and a number greater than 0. Target player reveals their library. If that
//! library contains exactly the chosen number of cards with the chosen name, Mindblaze deals 8 damage to that player.
//! Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mindblaze.MindblazeEffect", apply)];

/// Prompts for a nonland card name and a number from 1 to 4, reveals target player's library, deals 8 damage to that
/// player if the library contains exactly that many cards with the chosen name, then shuffles that library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let name_q = Query::Choice { message: "Choose a nonland card name".into(), choices: Vec::new() };
    let card_name = loop {
        match ask(game, d, you, &name_q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let num_choices: Vec<String> = (1..=4).map(|i| i.to_string()).collect();
    let num_q = Query::Choice { message: "Choose a number greater than 0".into(), choices: num_choices };
    let num_text = loop {
        match ask(game, d, you, &num_q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!("{} - Chosen number: [{}]", log::object(game, src), num_text);
        log::inform(game, line);
    }
    let lib = game.player(p).library.clone();
    if !lib.is_empty() {
        let shown = lib.iter().copied().map(|c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    let chosen_count: usize = num_text.trim().parse().unwrap_or(0);
    let matches = lib.iter().filter(|&&c| game.obj(c).name() == card_name).count();
    if matches == chosen_count {
        deal_damage(game, src, Target::Player(p), 8, false);
    }
    let mut library = std::mem::take(&mut game.player_mut(p).library);
    game.rng.shuffle(&mut library);
    game.player_mut(p).library = library;
    Some(())
}
