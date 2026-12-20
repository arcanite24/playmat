//! Expose the Culprit: "Choose one or both:
//! - Turn target face-down creature face up.
//! - Exile any number of face-up creatures you control with disguise in a face-down pile, shuffle that pile, then cloak
//!   them."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TurnFaceUpTargetEffect", turn_face_up_target),
    Handler::effect("ExposeTheCulprit.ExposeTheCulpritEffect", exile_and_cloak),
];

/// `TurnFaceUpTargetEffect`: turns the targeted face-down permanent face up.
fn turn_face_up_target(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Battlefield {
        turn_face_up_by(game, target, false, cx.controller());
    }
    Some(())
}

/// Whether `id` has a disguise ability (`AbilityPredicate(DisguiseAbility.class)`).
fn has_disguise(game: &Game, id: ObjId) -> bool {
    let is_disguise = |a: &AbilityDef| matches!(a, AbilityDef::MorphAbility { disguise: true, .. });
    game.obj(id).def.abilities.iter().any(is_disguise) || game.granted_abilities(id).iter().any(is_disguise)
}

/// Exiles any number of chosen face-up creatures you control with disguise face down, shuffles the pile, and cloaks
/// the nontoken cards onto the battlefield under your control.
fn exile_and_cloak(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let obj = game.obj(o);
            !obj.phased_out
                && !obj.face_down
                && obj.controller == you
                && game.has_type(o, CardType::Creature)
                && has_disguise(game, o)
        })
        .collect();
    let chosen = if can.is_empty() {
        loop {
            match ask(game, d, you, &Query::Cards { objs: Vec::new(), required: false }) {
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => break Vec::new(),
            }
            if d.stopped() {
                return None;
            }
        }
    } else {
        choose_cards(game, d, you, &can, &can, 0, can.len(), "face-up creatures you control with disguise")?
    };
    let mut exiled = Vec::new();
    for c in chosen {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile && !game.obj(c).token {
            game.obj_mut(c).exiled_face_down = true;
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    game.rng.shuffle(&mut exiled);
    if log::kept(game) {
        log::inform(game, format!("{} shuffles the face-down pile", log::player(you)));
    }
    manifest(game, d, you, &exiled, true);
    if d.stopped() {
        return None;
    }
    Some(())
}
