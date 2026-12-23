//! Aminatou, the Fateshifter: "+1: Draw a card, then put a card from your hand on top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AminatouTheFateshifter.AminatouPlusEffect", apply),
    Handler::effect("AminatouTheFateshifter.AminatouUltimateEffect", ultimate),
];

/// Draws a card, then chooses a card from hand and puts it on top of the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    dredge_or_draw(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            to_library(game, card, true);
        }
    }
    Some(())
}

/// Choose left or right; each player gains control of all nonland permanents other than Aminatou controlled by the
/// next player in the chosen direction.
fn ultimate(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let left = ask_choice_bool(game, d, you, "Choose left or right".into(), "Left", "Right")?;
    let seats = game.seats();
    if seats < 2 {
        return Some(());
    }
    let living: Vec<Seat> = (0..seats).filter(|&s| !game.player(s).lost).collect();
    if living.len() < 2 {
        return Some(());
    }
    let mut moves: Vec<(Seat, ObjId)> = Vec::new();
    for (idx, &cur) in living.iter().enumerate() {
        let next = if left {
            living[(idx + 1) % living.len()]
        } else {
            living[(idx + living.len() - 1) % living.len()]
        };
        for &perm in game.battlefield.iter() {
            if perm != src
                && !game.obj(perm).phased_out
                && game.obj(perm).controller == next
                && !game.has_type(perm, CardType::Land)
            {
                moves.push((cur, perm));
            }
        }
    }
    let eff = EffectDef::GainControlTargetEffect { duration: "EndOfGame".into() };
    for (recipient, perm) in moves {
        if game.obj(perm).zone == Zone::Battlefield {
            let item = StackItem { controller: recipient, ..cx.item.clone() };
            apply_each_effect(game, d, &item, std::slice::from_ref(&eff), &[vec![Target::Obj(perm)]], cx.source);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
