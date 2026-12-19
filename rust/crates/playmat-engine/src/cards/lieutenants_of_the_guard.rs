//! Lieutenants of the Guard: "Council's dilemma - When this creature enters, starting with you, each player votes for
//! strength or numbers. Put a +1/+1 counter on this creature for each strength vote and create a 1/1 white Soldier
//! creature token for each numbers vote."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LieutenantsOfTheGuard.LieutenantsOfTheGuardEffect", apply).tokens(&["SoldierToken"])];

/// Runs a two-choice vote starting with the controller, then adds +1/+1 counters for strength votes and creates
/// Soldier tokens for numbers votes.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut strength = 0i32;
    let mut numbers = 0i32;
    for offset in 0..game.seats() {
        let seat = (you + offset) % game.seats();
        if game.player(seat).lost {
            continue;
        }
        let vote = ask_choice_bool(
            game,
            d,
            seat,
            "Strength (+1/+1 counter) or Numbers (1/1 token)?".into(),
            "Strength (+1/+1 counter)",
            "Numbers (1/1 token)",
        )?;
        if vote {
            strength += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Strength (+1/+1 counter)", log::player(seat)));
            }
        } else {
            numbers += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Numbers (1/1 token)", log::player(seat)));
            }
        }
    }
    if strength > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", strength, Some(you));
    }
    if numbers > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, numbers);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
