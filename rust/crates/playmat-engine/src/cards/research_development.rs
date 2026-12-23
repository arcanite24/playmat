//! Research // Development: "Research: Choose up to four cards you own from outside the game and shuffle them into
//! your library."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ResearchDevelopment.ResearchEffect", apply),
    Handler::effect("ResearchDevelopment.DevelopmentEffect", development)
        .tokens(&["ResearchDevelopmentToken"]),
];

/// Optionally shuffles up to four cards you own from outside the game (your sideboard) into your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let msg = "Shuffle up to four cards you own from outside the game into your library?";
    if !choose_use(game, d, you, msg)? {
        return Some(());
    }
    let outside = game.player(you).outside.clone();
    if outside.is_empty() {
        log::inform(game, "You have no cards outside the game.".into());
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &outside, &outside, 0, 4, "cards you own from outside the game")?;
    if !chosen.is_empty() {
        for c in chosen {
            to_library(game, c, true);
        }
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    Some(())
}

/// Three times: creates a 3/1 red Elemental creature token unless any opponent chooses to have you draw a card.
fn development(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let seats = game.seats();
    for i in 0..3 {
        let mut make_token = true;
        for step in 1..seats {
            let opp = (you + step) % seats;
            if game.player(opp).lost {
                continue;
            }
            let prompt = format!("Allow {} to draw a card instead? ({})", log::player(you), i + 1);
            if choose_use(game, d, opp, &prompt)? {
                draw(game, you, 1);
                make_token = false;
                break;
            }
        }
        if make_token {
            cx.create_tokens(game, d, token, 1);
        }
    }
    Some(())
}
