//! Molten Sentry: "As Molten Sentry enters the battlefield, flip a coin. If the coin comes up heads, Molten Sentry
//! enters as a 5/2 creature with haste. If it comes up tails, Molten Sentry enters as a 2/5 creature with defender."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoltenSentry.MoltenSentryEffect", apply)];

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

/// Flips a coin as Molten Sentry enters and sets its base P/T and haste or defender accordingly.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let heads = flip_unwinnable(game, you, src);
    let (power, toughness, ability, desc) = if heads {
        (5, 2, AbilityDef::HasteAbility, "Heads: {} enters the battlefield as a 5/2 creature with haste")
    } else {
        (2, 5, AbilityDef::DefenderAbility, "Tails: {} enters the battlefield as a 2/5 creature with defender")
    };
    if log::kept(game) {
        let name = log::object(game, src);
        let msg = desc.replace("{}", &name);
        log::inform(game, msg);
    }
    let at = game.timestamp();
    game.base_pt_sets.push(crate::state::BasePtSet {
        id: src,
        zcc,
        power: Some(Amount::Fixed(power)),
        toughness: Some(Amount::Fixed(toughness)),
        source: src,
        controller: you,
        x: 0,
        at,
        until_eot: false,
    });
    Arc::make_mut(&mut game.grants).push(Grant {
        target: src,
        zcc,
        ability,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    Some(())
}
