//! Nightshade Assassin: "First strike. When Nightshade Assassin enters, you may reveal X black cards in your hand.
//! If you do, target creature gets -X/-X until end of turn. Madness {1}{B}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NightshadeAssassin.NightshadeAssassinEffect", apply)];

/// Prompts for how many black cards in hand to reveal (auto-returning 0 when there are none), reveals that many, and
/// gives the targeted creature -X/-X until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let black_in_hand: Vec<ObjId> =
        game.player(you).hand.iter().copied().filter(|&c| game.colors(c).contains(&Color::B)).collect();
    let max = black_in_hand.len() as i32;
    let amount = if max == 0 {
        0
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 0, max }) {
                Answer::Int(n) => break n.clamp(0, max),
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{} chooses to reveal {amount} black cards.", log::player(you)));
    }
    if amount <= 0 {
        return Some(());
    }
    let need = amount as usize;
    let chosen = choose_cards(game, d, you, &black_in_hand, &black_in_hand, need, need, "")?;
    if chosen.len() < need {
        return Some(());
    }
    if log::kept(game) {
        let names = chosen.iter().map(|&c| log::object(game, c)).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("{} reveals {}", log::player(you), names));
    }
    let unboost = -(chosen.len() as i32);
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            boost(game, target, unboost, unboost, Duration::EndOfTurn);
        }
    }
    Some(())
}
