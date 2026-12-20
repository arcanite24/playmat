//! Planeswalker's Scorn: "{3}{B}: Target opponent reveals a card at random from their hand. Target creature gets
//! -X/-X until end of turn, where X is the revealed card's mana value. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlaneswalkersScorn.PlaneswalkersScornEffect", apply)];

/// Reveals a card at random from target opponent's hand and gives target creature -X/-X until end of turn, where X is
/// the revealed card's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let revealed = hand[idx];
    let mv = game.obj(revealed).def.cost.mana_value() as i32;
    log::inform(game, format!("Planeswalker's Scorn: {} reveals {}", log::player(opp), log::object(game, revealed)));
    if let Some(target) = cx.obj(1) {
        if game.obj(target).zone == Zone::Battlefield {
            let zcc = game.obj(target).zcc;
            Arc::make_mut(&mut game.boosts).push(Boost {
                target,
                zcc,
                power: -mv,
                toughness: -mv,
                until_end_of_turn: true,
                until_turn_of: None,
                noncreature_too: false,
                switch: false,
            });
        }
    }
    Some(())
}
