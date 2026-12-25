//! Ravenloft Adventurer: "When Ravenloft Adventurer enters, you take the initiative. If a creature an opponent
//! controls would die, instead exile it and put a hit counter on it. Whenever Ravenloft Adventurer attacks, if
//! you've completed a dungeon, defending player loses 1 life for each card they own in exile with a hit counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "RavenloftAdventurer.RavenloftAdventurerReplacementEffect",
        &[EventType::ZoneChange],
        dies_applies,
        dies_replace,
    ),
    Handler::effect("RavenloftAdventurer.RavenloftAdventurerLifeEffect", life_loss),
];

/// Matches when a creature controlled by an opponent would die.
fn dies_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    ev.from == Some(Zone::Battlefield)
        && ev.to == Some(Zone::Graveyard)
        && game.has_type(id, CardType::Creature)
        && ev.player != cx.controller
}

/// Exiles the creature instead and puts a hit counter on it. Sets `ev.to = ev.from` so `Game::move_to` returns
/// immediately after our nested exile move instead of moving `id` a second time and clearing its hit counter.
fn dies_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    game.move_to(id, Zone::Exile);
    if game.obj(id).zone == Zone::Exile {
        add_counters_by(game, id, "hit", 1, Some(cx.controller));
    }
    ev.to = ev.from;
    true
}

/// Defending player loses 1 life for each card they own in exile with a hit counter on it.
fn life_loss(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let count = game
        .exile
        .iter()
        .filter(|&&c| {
            let o = game.obj(c);
            o.owner == player && o.counter("hit") > 0
        })
        .count() as i32;
    if count > 0 {
        lose_life(game, player, count);
    }
    Some(())
}
