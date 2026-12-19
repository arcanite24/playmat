//! Void: "Choose a number. Destroy all artifacts and creatures with mana value equal to that number. Then target
//! player reveals their hand and discards all nonland cards with mana value equal to the number."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Void.VoidEffect", apply)];

/// Chooses a non-negative integer, destroys all artifacts and creatures with that mana value, then has the targeted
/// player reveal their hand and discard all nonland cards with that mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let number = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    log::inform(game, format!("{} chooses {number}.", log::player(you)));
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out
                && (game.has_type(p, CardType::Artifact) || game.has_type(p, CardType::Creature))
                && game.obj(p).def.mana_value() as i32 == number
        })
        .collect();
    for p in perms {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: hand.iter().map(|&c| (c, Zone::Hand)).collect(),
        });
    }
    let to_discard: Vec<ObjId> = hand
        .into_iter()
        .filter(|&c| !game.has_type(c, CardType::Land) && game.obj(c).def.mana_value() as i32 == number)
        .collect();
    let mut discarded_any = false;
    for c in to_discard {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, target_player, c);
            discarded_any = true;
        }
    }
    if discarded_any {
        game.discarded_cards();
    }
    Some(())
}
