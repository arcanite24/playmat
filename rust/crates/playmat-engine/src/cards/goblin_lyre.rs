//! Goblin Lyre: "Sacrifice Goblin Lyre: Flip a coin. If you win the flip, Goblin Lyre deals damage to target
//! opponent or planeswalker equal to the number of creatures you control. If you lose the flip, Goblin Lyre deals
//! damage to you equal to the number of creatures that opponent or that planeswalker's controller controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinLyre.GoblinLyreEffect", apply)];

/// Winnable coin flip (`PlayerImpl.flipCoin(source, game, true)`).
fn flip_winnable(game: &mut Game, d: &mut dyn Decider, seat: Seat, source: ObjId) -> Option<bool> {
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
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(seat);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    Some(result == chosen)
}

/// Counts creatures controlled by `seat` on the battlefield (excluding phased-out permanents).
fn count_creatures(game: &Game, seat: Seat) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&p| !game.obj(p).phased_out && game.obj(p).controller == seat && game.has_type(p, CardType::Creature))
        .count() as i32
}

/// Flips a coin; on a win deals creature-count damage to the target, on a loss deals opponent's creature-count
/// damage to the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let target = cx.target(0);
    let opponent = match target {
        Some(Target::Player(p)) => Some(p),
        Some(Target::Obj(o)) => Some(game.obj(o).controller),
        None => None,
    };
    if flip_winnable(game, d, you, src)? {
        let damage = count_creatures(game, you);
        if let Some(t) = target {
            deal_damage(game, src, t, damage, false);
        }
    } else if let Some(opp) = opponent {
        let damage = count_creatures(game, opp);
        deal_damage(game, src, Target::Player(you), damage, false);
    }
    Some(())
}
