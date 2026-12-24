//! The Phasing of Zhalfir:
//! Read ahead
//! I, II: "Another target nonland permanent phases out. It can't phase in for as long as you control The Phasing of
//! Zhalfir."
//! III: "Destroy all creatures. For each creature destroyed this way, its controller creates a 2/2 black Phyrexian
//! creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule(
        "ThePhasingOfZhalfir.ThePhasingOfZhalfirPhaseEffect",
        Rule::CantPhaseIn(cant_phase_in),
    )
    .on_start(point)
    .lasting(),
    Handler::effect("ThePhasingOfZhalfir.ThePhasingOfZhalfirDestroyEffect", destroy_all)
        .tokens(&["PhyrexianToken"]),
];

/// Records the phased-out target permanent and the Saga source with their current zone-change counts.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some((Target::Obj(c), _)) = cx.targets.first() else { return Some(Vec::new()) };
    Some(vec![
        (Target::Obj(*c), game.obj(*c).zcc),
        (Target::Obj(cx.source), game.obj(cx.source).zcc),
    ])
}

/// Stops the targeted permanent from phasing in while you still control this same Saga on the battlefield.
fn cant_phase_in(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && cx.target_obj(game, 1).is_some_and(|s| {
            let o = game.obj(s);
            o.zone == Zone::Battlefield && !o.phased_out && o.controller == cx.controller
        })
}

/// Destroys all creatures (allowing regeneration). For each creature actually destroyed, its controller creates a
/// 2/2 black Phyrexian creature token.
fn destroy_all(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets: Vec<(ObjId, u32, Seat)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .map(|p| {
            let o = game.obj(p);
            (p, o.zcc, o.controller)
        })
        .collect();
    let mut destroyed = vec![0i32; game.seats()];
    for (p, zcc, ctrl) in targets {
        if game.obj(p).zone == Zone::Battlefield && game.obj(p).zcc == zcc {
            destroy_with(game, p, true);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                destroyed[ctrl] += 1;
            }
        }
    }
    let Some(token) = cx.tokens.first() else { return Some(()) };
    for (seat, n) in destroyed.into_iter().enumerate() {
        if n > 0 {
            let e = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: crate::card::Amount::Fixed(n),
                tapped_and_attacking: false,
                tapped: false,
                attacking: false,
                sacrifice_at_end_of_combat: false,
                sacrifice_at_next_end_step: false,
                haste_until_end_of_turn: false,
                also: None,
                additional_tokens: Vec::new(),
                attach_source: None,
            };
            cx.run_as(game, d, &[e], seat);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
