//! Goblin Assassin: "Whenever Goblin Assassin or another Goblin enters, each player flips a coin. Each player whose
//! coin comes up tails sacrifices a creature of their choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinAssassin.GoblinAssassinTriggeredEffect", apply)];

/// Living players in turn order starting from `you`.
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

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

/// Each player flips a coin; players who flip tails choose a creature to sacrifice, then all chosen are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let rule = item_rule(game, cx.item);
    let mut to_sac: Vec<ObjId> = Vec::new();
    for p in in_range(game, cx.controller()) {
        if !flip_unwinnable(game, p, cx.source_id()) {
            let creatures: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| {
                    !game.obj(o).phased_out && game.obj(o).controller == p && game.has_type(o, CardType::Creature)
                })
                .collect();
            if !creatures.is_empty() {
                let picked = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
                to_sac.extend(picked);
            }
        }
    }
    for o in to_sac {
        if game.obj(o).zone == Zone::Battlefield {
            sacrifice(game, o);
        }
    }
    Some(())
}
