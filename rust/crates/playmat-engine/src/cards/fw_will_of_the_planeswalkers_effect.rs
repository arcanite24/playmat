//! `WillOfThePlaneswalkersEffect`: "Will of the Planeswalkers: Starting with you, each player votes
//! for planeswalk or chaos. If planeswalk gets more votes, planeswalk. If chaos gets more votes or
//! the vote is tied, chaos ensues." (Path of the Animist, Path of the Enigma, Path of the Ghosthunter)
//! Matches Mage's `WillOfThePlaneswalkersEffect.java`, which runs the TwoChoiceVote and leaves the
//! planechase transition itself unimplemented.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WillOfThePlaneswalkersEffect", apply)];

/// Runs a two-choice vote between planeswalk and chaos, starting with the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut planeswalk_votes = 0usize;
    let mut chaos_votes = 0usize;
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let vote_planeswalk = ask_choice_bool(
            game,
            d,
            p,
            "Vote for planeswalk or chaos".into(),
            "Planeswalk",
            "Chaos",
        )?;
        if vote_planeswalk {
            planeswalk_votes += 1;
            log::inform(game, format!("{} voted for Planeswalk", log::player(p)));
        } else {
            chaos_votes += 1;
            log::inform(game, format!("{} voted for Chaos", log::player(p)));
        }
    }
    if planeswalk_votes > chaos_votes {
        log::inform(game, "Will of the Planeswalkers: planeswalk gets more votes".into());
    } else {
        log::inform(game, "Will of the Planeswalkers: chaos ensues".into());
    }
    Some(())
}
