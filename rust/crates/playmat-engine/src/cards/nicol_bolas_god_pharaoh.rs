//! Nicol Bolas, God-Pharaoh:
//! - "+2: Target opponent exiles cards from the top of their library until they exile a nonland card. Until end of
//!   turn, you may cast that card without paying its mana cost." (`NicolBolasGodPharaohPlusTwoEffect`)
//! - "+1: Each opponent exiles two cards from their hand." (`NicolBolasGodPharaohPlusOneEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NicolBolasGodPharaoh.NicolBolasGodPharaohPlusTwoEffect", plus_two),
    Handler::effect("NicolBolasGodPharaoh.NicolBolasGodPharaohPlusOneEffect", plus_one),
];

/// Exiles cards from the top of target opponent's library until a nonland card is exiled. Until end of turn, you may
/// cast that nonland card without paying its mana cost.
fn plus_two(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if game.player(opp).lost {
        return Some(());
    }
    let turn = game.turn;
    while let Some(card) = game.player(opp).library.first().copied() {
        let is_land = game.obj(card).def.types.contains(&CardType::Land);
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone != Zone::Exile {
            break;
        }
        if is_land {
            continue;
        }
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.play_free = true;
        o.cast_only = true;
        break;
    }
    Some(())
}

/// Each opponent chooses up to two cards (exactly `min(2, hand.len())`) from their hand, then all chosen cards are
/// exiled.
fn plus_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let opps: Vec<Seat> = (1..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut to_exile: Vec<ObjId> = Vec::new();
    for opp in &opps {
        let hand = game.player(*opp).hand.clone();
        let need = hand.len().min(2);
        if need == 0 {
            continue;
        }
        let mut chosen: Vec<ObjId> = Vec::new();
        while chosen.len() < need {
            let left: Vec<ObjId> = hand.iter().copied().filter(|c| !chosen.contains(c)).collect();
            match ask(game, d, *opp, &Query::Cards { objs: left.clone(), required: true }) {
                Answer::Obj(o) if left.contains(&o) => chosen.push(o),
                Answer::Stop => return None,
                _ => {
                    if d.stopped() {
                        return None;
                    }
                }
            }
        }
        to_exile.extend(chosen);
    }
    for card in to_exile {
        if game.obj(card).zone == Zone::Hand {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}
