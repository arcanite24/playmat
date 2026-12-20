//! The Deck of Many Things: "{2}, {T}: Roll a d20 and subtract the number of cards in your hand. If the result is
//! 0 or less, discard your hand.
//! - 1-9 | Return a card at random from your graveyard to your hand.
//! - 10-19 | Draw two cards.
//! - 20 | Put a creature card from any graveyard onto the battlefield under your control. When that creature dies,
//!   its owner loses the game."

use super::*;
use crate::card::Filter;

const DELAYED_CHECK: &str = "TheDeckOfManyThings.TheDeckOfManyThingsDelayedTriggeredAbility";
const LOSE_EFFECT: &str = "TheDeckOfManyThings.TheDeckOfManyThingsLoseEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheDeckOfManyThings.TheDeckOfManyThingsEffect", apply),
    Handler::effect("TheDeckOfManyThings.TheDeckOfManyThingsLoseEffect", lose_owner),
    Handler::trigger(
        "TheDeckOfManyThings.TheDeckOfManyThingsDelayedTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new TheDeckOfManyThingsLoseEffect(), false, StaticFilters.FILTER_PERMANENT)",
        is_that_creature,
    ),
];

/// Rolls a d20, subtracts hand size, discards hand if 0 or less, and applies the result table.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rolled = roll_die(game, you, 20, cx.source_id());
    if crate::log::kept(game) {
        let from = format!(" (source: {})", crate::log::object(game, cx.source_id()));
        crate::log::inform(
            game,
            format!("[Roll a die] {} rolled a d20, result: {}{}", crate::log::player(you), rolled, from),
        );
    }
    let result = rolled - game.player(you).hand.len() as i32;
    if result <= 0 {
        let hand = game.player(you).hand.clone();
        if !hand.is_empty() {
            for c in hand {
                discard_card(game, you, c);
            }
            game.discarded_cards();
        }
    }
    match result {
        1..=9 => {
            let ret = EffectDef::ReturnFromGraveyardAtRandomEffect {
                filter: Filter::of(Vec::new()),
                to: "hand".into(),
                amount: 1,
            };
            cx.run(game, d, &[ret]);
            if d.stopped() {
                return None;
            }
        }
        10..=19 => {
            draw(game, you, 2);
        }
        20 => {
            reanimate_with_lose_trigger(game, d, cx, you)?;
        }
        _ => {}
    }
    Some(())
}

/// Puts a chosen creature card from any graveyard onto the battlefield under your control (not a target) and adds
/// the delayed trigger "When that creature dies, its owner loses the game."
fn reanimate_with_lose_trigger(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx, you: Seat) -> Option<()> {
    let mut candidates = Vec::new();
    for p in 0..game.seats() {
        for &c in &game.player(p).graveyard {
            if game.has_type(c, CardType::Creature) {
                candidates.push(c);
            }
        }
    }
    if candidates.is_empty() {
        return Some(());
    }
    let msg = "Put a creature card from any graveyard onto the battlefield under your control.";
    game.set_card_prompt(msg, &candidates);
    let q = Query::Cards { objs: candidates.clone(), required: true };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Obj(o) if candidates.contains(&o) => break o,
            Answer::Stop => {
                game.card_prompt = None;
                return None;
            }
            _ => {}
        }
    };
    game.card_prompt = None;
    enter_battlefield(game, d, chosen, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(chosen).zone != Zone::Battlefield {
        return Some(());
    }
    let Ok(delayed) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CreateDelayedTriggerEffect",
        "end_of_turn": false,
        "once": false,
        "ability": {
            "class": "TriggeredAbility",
            "on": {"e": "dies_all", "filter": [], "include_self": true},
            "check": DELAYED_CHECK,
            "effects": [{"class": "CardEffect", "handler": LOSE_EFFECT}],
            "optional": false,
            "rule": "When that creature dies, its owner loses the game."
        }
    })) else {
        return Some(());
    };
    cx.run_on(game, d, &[delayed], vec![Target::Obj(chosen)]);
    Some(())
}

/// Checks that the dying permanent matches the `(target, zcc)` stored on the delayed trigger.
fn is_that_creature(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let Some(zcc) = dt.target_zcc.first().and_then(|zs| zs.first().copied()) else {
        return false;
    };
    let Some((dying, _)) = item.died else { return false };
    dying == target && game.obj(dying).zcc == zcc
}

/// Makes the dying creature's owner lose the game (honoring "can't lose the game").
fn lose_owner(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let perm = cx.item.died.map(|(o, _)| o).or_else(|| cx.obj(0))?;
    let owner = game.obj(perm).owner;
    if !game.player(owner).lost
        && !game.player(owner).won
        && !game.over
        && !cant_lose_or_win(game, owner, false)
    {
        game.player_mut(owner).lost = true;
        if crate::log::kept(game) {
            let line = format!("{} has lost the game", crate::log::player(owner));
            crate::log::inform(game, line);
        }
        let alive: Vec<Seat> = (0..game.seats()).filter(|s| !game.player(*s).lost).collect();
        if alive.len() <= 1 {
            if let (Some(w), true) = (alive.first(), crate::log::kept(game)) {
                let line = format!("{} has won the game", crate::log::player(*w));
                crate::log::inform(game, line);
            }
            game.over = true;
        }
    }
    Some(())
}
