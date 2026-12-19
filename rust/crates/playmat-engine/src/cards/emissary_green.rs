//! Emissary Green: "Whenever Emissary Green attacks, starting with you, each player votes for profit or security. You
//! create a number of Treasure tokens equal to twice the number of profit votes. Put a number of +1/+1 counters on each
//! creature you control equal to the number of security votes."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmissaryGreen.EmissaryGreenEffect", apply).tokens(&["TreasureToken"])];

/// Runs a two-choice vote starting with the controller, then creates two Treasure tokens per profit vote and puts a
/// +1/+1 counter per security vote on each creature the controller controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut profit = 0i32;
    let mut security = 0i32;
    for i in 0..game.seats() {
        let seat = (you + i) % game.seats();
        if game.player(seat).lost {
            continue;
        }
        let vote = ask_choice_bool(
            game,
            d,
            seat,
            "Profit (treasure) or Security (+1/+1 counters)?".into(),
            "Profit (treasure)",
            "Security (+1/+1 counters)",
        )?;
        if vote {
            profit += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Profit (treasure)", log::player(seat)));
            }
        } else {
            security += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Security (+1/+1 counters)", log::player(seat)));
            }
        }
    }
    if profit > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 2 * profit);
            if d.stopped() {
                return None;
            }
        }
    }
    if security > 0 {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Creature))
            .collect();
        for c in creatures {
            add_counters_by(game, c, "+1/+1", security, Some(you));
        }
    }
    Some(())
}
