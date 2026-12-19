//! Yusri, Fortune's Flame: "Whenever Yusri, Fortune's Flame attacks, choose a number between 1 and 5. Flip that many
//! coins. For each flip you win, draw a card. For each flip you lose, Yusri deals 2 damage to you. If you won five
//! flips this way, you may cast spells from your hand this turn without paying their mana costs."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("YusriFortunesFlame.YusriFortunesFlameEffect", apply)];

/// Mirrors `PlayerImpl.flipCoin(source, game, true)`: asks Heads or tails, flips, runs `FlipCoins` replacements, and
/// logs the flip result.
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

/// Asks for 1 to 5 flips, flips that many winnable coins, draws for wins, deals 2 damage per loss, and if 5 flips were
/// won grants casting spells from hand without paying their mana costs until end of turn.
/// Note: `game.any_static` only checks battlefield permanents and `game.grants`, so the free-cast static is attached
/// to Yusri until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let flips = loop {
        match ask(game, d, you, &Query::Amount { min: 1, max: 5 }) {
            Answer::Int(n) => break n.clamp(1, 5),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let mut wins = 0;
    for _ in 0..flips {
        if flip_coin_winnable(game, d, you, src)? {
            wins += 1;
        }
    }
    let losses = flips - wins;
    if wins > 0 {
        draw(game, you, wins as usize);
    }
    if losses > 0 {
        deal_damage(game, src, Target::Player(you), 2 * losses, false);
    }
    if wins >= 5 && cx.source_on_battlefield(game) {
        let ability = AbilityDef::SimpleStaticAbility {
            effects: vec![EffectDef::CastFromHandWithoutPayingManaCostEffect {
                filter: Filter::default(),
                from_hand: true,
            }],
            graveyard: false,
            rule: "You may cast spells from your hand without paying their mana costs.".into(),
        };
        Arc::make_mut(&mut game.grants).push(Grant {
            target: src,
            zcc: src_zcc,
            ability,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
