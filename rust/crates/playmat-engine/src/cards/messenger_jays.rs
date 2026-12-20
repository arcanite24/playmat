//! Messenger Jays: "Flying. Council's dilemma -- When Messenger Jays enters, starting with you, each player votes for
//! feather or quill. Put a +1/+1 counter on Messenger Jays for each feather vote and draw a card for each quill vote.
//! For each card drawn this way, discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MessengerJays.MessengerJaysEffect", apply)];

/// Starting with the controller, each player votes for Feather (true) or Quill (false). Adds that many +1/+1 counters
/// to Messenger Jays for Feather votes, then draws a card for each Quill vote and discards as many cards as drawn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut feather_count = 0i32;
    let mut quill_count = 0usize;
    let msg = "Vote: Feather (+1/+1 counter) (Yes) or Quill (draw a card) (No)?";
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if choose_use(game, d, p, msg)? {
            feather_count += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Feather (+1/+1 counter)", log::player(p)));
            }
        } else {
            quill_count += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Quill (draw a card)", log::player(p)));
            }
        }
    }
    if feather_count > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", feather_count, Some(you));
    }
    if quill_count > 0 {
        let before = game.player(you).hand.len();
        dredge_or_draw(game, d, you, quill_count);
        if d.stopped() {
            return None;
        }
        let drawn = game.player(you).hand.len().saturating_sub(before) as i32;
        if drawn > 0 {
            discard(game, d, you, drawn);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
