//! Planar Chaos: "At the beginning of your upkeep, flip a coin. If you lose the flip, sacrifice Planar Chaos.
//! Whenever a player casts a spell, that player flips a coin. If they lose the flip, counter that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PlanarChaos.PlanarChaosUpkeepEffect", upkeep_flip),
    Handler::effect("PlanarChaos.PlanarChaosCastAllEffect", cast_flip),
];

/// `PlayerImpl.flipCoin(source, game, true)`: asks Heads or tails, flips, runs `FlipCoins` replacements, and logs.
fn flip_coin_winnable(game: &mut Game, d: &mut dyn Decider, controller: Seat, source: ObjId) -> Option<bool> {
    let chosen = choose_use(game, d, controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, controller)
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
        let p = log::player(controller);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    Some(result == chosen)
}

/// Flips a coin at upkeep; if the controller loses, sacrifices Planar Chaos.
fn upkeep_flip(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !flip_coin_winnable(game, d, you, src)? && cx.source_on_battlefield(game) {
        sacrifice(game, src);
    }
    Some(())
}

/// The spell's controller flips a coin; if they lose, counters the spell.
fn cast_flip(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(spell)) = cx.item.targets.iter().flatten().find(|t| matches!(t, Target::Obj(_))).copied()
    else {
        return Some(());
    };
    let caster = game.obj(spell).controller;
    let src = cx.source_id();
    if !flip_coin_winnable(game, d, caster, src)? {
        if log::kept(game) {
            log::inform(game, format!("{}: {} countered", log::object(game, src), log::object(game, spell)));
        }
        if game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
            note_countered(game, spell, src, cx.controller());
            Arc::make_mut(&mut game.stack)
                .retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
            game.move_to(spell, Zone::Graveyard);
        }
    }
    Some(())
}
