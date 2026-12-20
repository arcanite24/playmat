//! Khorvath's Fury: "For each player, choose friend or foe. Each friend discards all cards from their hand, then
//! draws that many cards plus one. Khorvath's Fury deals damage to each foe equal to the number of cards in their
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KhorvathsFury.KhorvathsFuryEffect", apply)];

/// Chooses friend or foe for each player in turn order; friends discard their hands then draw that many cards plus
/// one, and foes take damage equal to the number of cards in their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut friends = Vec::new();
    let mut foes = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let is_friend = choose_use(game, d, you, &format!("Is {} friend or foe?", log::player(p)))?;
        if is_friend {
            friends.push(p);
        } else {
            foes.push(p);
        }
    }
    let mut to_draw = vec![0i32; seats];
    for &p in &friends {
        let hand_size = game.player(p).hand.len() as i32;
        if hand_size > 0 {
            discard(game, d, p, hand_size);
            if d.stopped() {
                return None;
            }
            to_draw[p] = hand_size;
        }
    }
    for &p in &friends {
        if !game.player(p).lost {
            draw(game, p, (to_draw[p] + 1) as usize);
        }
    }
    let src = cx.source_id();
    for &p in &foes {
        if !game.player(p).lost {
            let n = game.player(p).hand.len() as i32;
            if n > 0 {
                deal_damage(game, src, Target::Player(p), n, false);
            }
        }
    }
    Some(())
}
