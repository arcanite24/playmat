//! Elrond of the White Council: "Secret council: When Elrond of the White Council enters, each player secretly votes
//! for fellowship or aid, then those votes are revealed. For each fellowship vote, the voter chooses a creature they
//! control. You gain control of each creature chosen this way, and they gain 'This creature can't attack its owner.'
//! Then for each aid vote, put a +1/+1 counter on each creature you control."

use super::*;
use crate::state::{ControlChange, ControlUntil, Grant};

const CANT_ATTACK_OWNER: &str = "ElrondOfTheWhiteCouncil.CantAttackItsOwnerEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ElrondOfTheWhiteCouncil.ElrondOfWhiteCouncilEffect", apply),
    Handler::restriction(CANT_ATTACK_OWNER, cant_attack_owner_applies, &[Restrict::CantAttack(always_true)]),
];

/// Runs the secret council vote, gains control of creatures chosen for fellowship votes with the attack restriction
/// (approximated as cant-attack when controlled by a non-owner, matching the engine's defender-less restriction hook),
/// then puts +1/+1 counters on each creature the controller controls for each aid vote.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();

    let mut fellowship_votes: Vec<(Seat, usize)> = Vec::new();
    let mut aid_count: i32 = 0;
    let mut revealed: Vec<(Seat, bool)> = Vec::new();
    for &p in &players {
        let vote_fellowship = choose_use(game, d, p, "Vote for Fellowship or Aid?")?;
        revealed.push((p, vote_fellowship));
        if vote_fellowship {
            fellowship_votes.push((p, 1));
        } else {
            aid_count += 1;
        }
    }
    if log::kept(game) {
        for &(p, vote_fellowship) in &revealed {
            let label = if vote_fellowship { "Fellowship" } else { "Aid" };
            log::inform(game, format!("{} voted for {}", log::player(p), label));
        }
    }

    let mut chosen_creatures: Vec<ObjId> = Vec::new();
    let rule = item_rule(game, cx.item);
    for (p, count) in fellowship_votes {
        for _ in 0..count {
            let pool: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == p && game.has_type(o, CardType::Creature))
                .collect();
            if pool.is_empty() {
                continue;
            }
            if let Some(&picked) = choose_cards(game, d, p, &pool, &pool, 1, 1, &rule)?.first() {
                if log::kept(game) {
                    log::inform(
                        game,
                        format!(
                            "{} has chosen {} (source: {})",
                            log::player(p),
                            log::object(game, picked),
                            log::object(game, src)
                        ),
                    );
                }
                if !chosen_creatures.contains(&picked) {
                    chosen_creatures.push(picked);
                }
            }
        }
    }

    let cant_attack_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK_OWNER})).ok()?;
    let cant_attack_ability = AbilityDef::SimpleStaticAbility {
        effects: vec![cant_attack_eff],
        graveyard: false,
        rule: "This creature can't attack its owner".into(),
    };
    for creature in chosen_creatures {
        if game.obj(creature).zone != Zone::Battlefield {
            continue;
        }
        let before = game.obj(creature).controller;
        let zcc = game.obj(creature).zcc;
        game.control_changes.push(ControlChange {
            target: creature,
            zcc,
            to: you,
            before,
            until: ControlUntil::Forever,
        });
        if before != you {
            set_controller(game, creature, you);
        }
        Arc::make_mut(&mut game.grants).push(Grant {
            target: creature,
            zcc,
            ability: cant_attack_ability.clone(),
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }

    if aid_count > 0 {
        let yours: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
            .collect();
        for c in yours {
            add_counters_by(game, c, "+1/+1", aid_count, Some(you));
        }
    }

    Some(())
}

/// Restricts the creature from attacking while controlled by someone other than its owner (2-player approximation, as
/// `Restrict::CantAttack` has no defender parameter).
fn cant_attack_owner_applies(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    permanent == cx.source && game.obj(permanent).controller != game.obj(permanent).owner
}

fn always_true(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
