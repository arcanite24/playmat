//! Mana Clash: "You and target opponent each flip a coin. Mana Clash deals 1 damage to each player whose coin comes
//! up tails. Repeat this process until both players' coins come up heads on the same flip."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaClash.ManaClashEffect", apply)];

/// Non-winnable coin flip (`PlayerImpl.flipCoin(source, game, false)`): true for heads, false for tails.
fn flip_unwinnable(game: &mut Game, seat: Seat, source: ObjId) -> bool {
    let mut heads = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(heads),
            combat: false,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, seat)
        };
        if !cards::replace_event(game, &mut ev, 0) {
            heads = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let line = format!("{} flipped {}{}", log::player(seat), if heads { "Heads" } else { "Tails" }, from);
        log::inform(game, line);
    }
    heads
}

fn cannot_continue(game: &Game, you: Seat, opp: Seat) -> bool {
    game.player(you).lost
        || game.player(opp).lost
        || (game.player(you).life <= 0 && !cards::cant_lose_or_win(game, you, false))
        || (game.player(opp).life <= 0 && !cards::cant_lose_or_win(game, opp, false))
}

/// Repeatedly flips a coin for both players, dealing 1 damage for each tails, until both flip heads together.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    loop {
        if cannot_continue(game, you, opp) {
            return Some(());
        }
        let you_heads = flip_unwinnable(game, you, src);
        let opp_heads = flip_unwinnable(game, opp, src);
        if !you_heads {
            deal_damage(game, src, Target::Player(you), 1, false);
        }
        if !opp_heads {
            deal_damage(game, src, Target::Player(opp), 1, false);
        }
        if you_heads && opp_heads {
            break;
        }
    }
    Some(())
}
