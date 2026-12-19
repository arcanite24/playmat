//! Raging River: "Whenever one or more creatures you control attack, each defending player divides all creatures
//! without flying they control into a 'left' pile and a 'right' pile. Then, for each attacking creature you control,
//! choose 'left' or 'right.' That creature can't be blocked this combat except by creatures with flying and creatures
//! in a pile with the chosen label."

use super::*;
use crate::state::ResolvedStatic;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RagingRiver.RagingRiverEffect", apply),
    Handler::restriction("RagingRiver.RagingRiverCantBlock", r_applies, &[Restrict::CantBeBlocked(r_cant_be_blocked)]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let battlefield: Vec<ObjId> = game.battlefield.iter().copied().collect();

    let mut defenders: Vec<Seat> = Vec::new();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if battlefield.iter().any(|&a| game.obj(a).attacking == Some(p)) {
            defenders.push(p);
        }
    }

    let mut left: Vec<ObjId> = Vec::new();
    let mut right: Vec<ObjId> = Vec::new();

    for defender in defenders {
        let blockers: Vec<ObjId> = battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == defender
                    && game.has_type(p, CardType::Creature)
                    && !game.has_ability(p, &AbilityDef::FlyingAbility)
            })
            .collect();
        let chosen = if blockers.is_empty() {
            Vec::new()
        } else {
            choose_cards(
                game,
                d,
                defender,
                &blockers,
                &blockers,
                0,
                usize::MAX,
                "creatures without flying you control to assign to the \"left\" pile (creatures not chosen will be assigned to the \"right\" pile)",
            )?
        };
        let mut left_log = Vec::new();
        let mut right_log = Vec::new();
        for b in blockers {
            if chosen.contains(&b) {
                left.push(b);
                left_log.push(b);
            } else {
                right.push(b);
                right_log.push(b);
            }
        }
        if log::kept(game) {
            let left_names: Vec<String> = left_log.iter().map(|&p| log::object(game, p)).collect();
            let right_names: Vec<String> = right_log.iter().map(|&p| log::object(game, p)).collect();
            log::inform(game, format!("Left pile of {}: {}", log::player(defender), left_names.join(", ")));
            log::inform(game, format!("Right pile of {}: {}", log::player(defender), right_names.join(", ")));
        }
    }

    let attackers: Vec<ObjId> = battlefield
        .iter()
        .copied()
        .filter(|&a| game.obj(a).controller == controller && game.obj(a).attacking.is_some())
        .collect();

    for attacker in attackers {
        let Some(defender) = game.obj(attacker).attacking else { continue };
        let allowed_pile: Vec<ObjId> = if left.is_empty() && right.is_empty() {
            Vec::new()
        } else {
            let msg = format!("{}: attacking {}", game.obj(attacker).def.name, log::player(defender));
            let pick_left = choose_use(game, d, controller, &msg)?;
            if log::kept(game) {
                let side = if pick_left { "left" } else { "right" };
                log::inform(
                    game,
                    format!("{}: attacks {} ({})", log::object(game, attacker), side, log::player(defender)),
                );
            }
            if pick_left { left.clone() } else { right.clone() }
        };

        if let Ok(eff) = serde_json::from_value::<EffectDef>(serde_json::json!({
            "class": "CardStatic",
            "handler": "RagingRiver.RagingRiverCantBlock"
        })) {
            let mut targets = Vec::with_capacity(1 + allowed_pile.len());
            targets.push((Target::Obj(attacker), game.obj(attacker).zcc));
            for b in allowed_pile {
                targets.push((Target::Obj(b), game.obj(b).zcc));
            }
            let ts = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect: eff,
                source: cx.source_id(),
                controller,
                timestamp: ts,
                targets,
                until_turn_of: None,
                lasting: false,
            });
        }
    }
    Some(())
}

fn r_applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(attacker)
}

fn r_cant_be_blocked(game: &Game, cx: &StaticCx, _attacker: ObjId, blocker: ObjId) -> bool {
    if !matches!(
        game.step,
        Some(
            Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    ) {
        return false;
    }
    if game.has_ability(blocker, &AbilityDef::FlyingAbility) {
        return false;
    }
    let bzcc = game.obj(blocker).zcc;
    cx.targets.len() <= 1 || !cx.targets[1..].iter().any(|(t, z)| *t == Target::Obj(blocker) && *z == bzcc)
}
