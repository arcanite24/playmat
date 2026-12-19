//! Game of Chaos: "Flip a coin. If you win the flip, you gain 1 life and target opponent loses 1 life, and you decide
//! whether to flip again. If you lose the flip, you lose 1 life and that opponent gains 1 life, and that player decides
//! whether to flip again. Double the life stakes with each flip."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GameOfChaos.GameOfChaosEffect", apply)];

/// Mirrors `PlayerImpl.flipCoins` for a single flip: returns `Some(true)` if `seat` won the flip.
fn flip_coin(game: &mut Game, d: &mut dyn Decider, seat: Seat, source: ObjId) -> Option<bool> {
    let chosen = choose_use(game, d, seat, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, seat)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game)
            .map(|s| format!(" (source: {})", log::object(game, s)))
            .unwrap_or_default();
        let p = log::player(seat);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    Some(result == chosen)
}

fn cannot_continue(game: &Game, you: Seat, opp: Seat) -> bool {
    game.player(you).lost
        || game.player(opp).lost
        || (game.player(you).life <= 0 && !cards::cant_lose_or_win(game, you, false))
        || (game.player(opp).life <= 0 && !cards::cant_lose_or_win(game, opp, false))
}

/// Runs the coin-flip loop, doubling the life stakes after each flip while the last winner chooses to continue and
/// both players can keep playing.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let src = cx.source_id();
    let mut continue_flipping = true;
    let mut you_won_flip = flip_coin(game, d, you, src)?;
    let mut you_won_last_flip = false;
    let mut life_amount: i32 = 1;
    while continue_flipping {
        if you_won_flip {
            gain_life(game, you, life_amount);
            lose_life_by(game, opp, life_amount, Some(src), false);
            if !cannot_continue(game, you, opp) {
                let msg = format!("You gained {life_amount} life! Flip again for double the life stakes?");
                continue_flipping = choose_use(game, d, you, &msg)?;
                you_won_last_flip = true;
            }
        } else {
            gain_life(game, opp, life_amount);
            lose_life_by(game, you, life_amount, Some(src), false);
            if !cannot_continue(game, you, opp) {
                let msg = format!("You gained {life_amount} life! Flip again for double the life stakes?");
                continue_flipping = choose_use(game, d, opp, &msg)?;
                you_won_last_flip = false;
            }
        }
        if cannot_continue(game, you, opp) {
            continue_flipping = false;
        }
        if continue_flipping {
            life_amount = life_amount.saturating_mul(2);
            you_won_flip = if you_won_last_flip {
                flip_coin(game, d, you, src)?
            } else {
                !flip_coin(game, d, opp, src)?
            };
        }
    }
    Some(())
}
