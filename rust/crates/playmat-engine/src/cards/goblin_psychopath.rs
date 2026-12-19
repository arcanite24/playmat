//! Goblin Psychopath: "Whenever Goblin Psychopath attacks or blocks, flip a coin. If you lose the flip, the next
//! time it would deal combat damage this turn, it deals that damage to you instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GoblinPsychopath.GoblinPsychopathEffect",
    &[EventType::DamagePermanent, EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(flip_on_start)];

/// Flips a coin as the trigger resolves; if the controller loses, arms the one-shot redirection.
fn flip_on_start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let chosen = choose_use(game, d, cx.controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(cx.source),
            ..cards::Event::new(cards::EventType::FlipCoins, cx.controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    let won = result == chosen;
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(cx.controller);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if won { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    cx.set_left(game, if won { 0 } else { 1 });
    Some(cx.targets.to_vec())
}

/// Armed after a lost flip: the next combat damage event dealt by Goblin Psychopath this turn.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 0) > 0 && ev.combat && ev.amount > 0 && ev.source == Some(cx.source)
}

/// Redirects that combat damage to Goblin Psychopath's controller and consumes the effect.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(src) = ev.source else { return false };
    let amount = ev.amount;
    cx.set_left(game, 0);
    if log::kept(game) {
        let line = format!(
            "{}: Redirected {} damage to {}",
            game.obj(cx.source).name(),
            amount,
            log::player(cx.controller)
        );
        log::inform(game, line);
    }
    game.damage_applied = Some(ev.applied.clone());
    let life = deal_damage(game, src, Target::Player(cx.controller), amount, ev.combat);
    if ev.combat && life > 0 {
        game.redirected_life.push(life);
    }
    ev.amount = 0;
    true
}
