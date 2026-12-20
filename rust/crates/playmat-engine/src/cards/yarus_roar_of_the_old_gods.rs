//! Yarus, Roar of the Old Gods: "Other creatures you control have haste. Whenever one or more face-down creatures you
//! control deal combat damage to a player, draw a card. Whenever a face-down creature you control dies, return it to
//! the battlefield face down under its owner's control if it's a permanent card, then turn it face up."

use super::*;
use crate::card::FaceDown;
use std::sync::Arc;

pub const HANDLERS: &[Handler] = &[Handler::effect("YarusRoarOfTheOldGods.YarusRoarOfTheOldGodsEffect", apply)];

/// Returns the dying permanent card(s) to the battlefield face down (untapped) under their owner's control, then
/// turns each one that entered face up (controlled by Yarus's controller). Nonpermanent cards and tokens stay put.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&c| {
            let o = game.obj(c);
            o.zone == Zone::Graveyard && !o.token && o.def.is_permanent_card()
        })
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        let full = game.obj(c).def.clone();
        let def = full.face_down(FaceDown::Morph);
        let o = game.obj_mut(c);
        o.face_up = Some(full);
        o.face_down = true;
        o.face_down_as = Some(FaceDown::Morph);
        o.def = Arc::new(def);
    }
    for &c in &cards {
        let owner = game.obj(c).owner;
        put_onto_battlefield(game, d, c, owner);
        if game.obj(c).zone != Zone::Battlefield {
            if let Some(full) = game.obj_mut(c).face_up.take() {
                let o = game.obj_mut(c);
                o.def = full;
                o.face_down = false;
                o.face_down_as = None;
            }
        }
        if d.stopped() {
            return None;
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Battlefield {
            turn_face_up_by(game, c, false, you);
        }
    }
    Some(())
}
