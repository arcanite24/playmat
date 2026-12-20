//! Orzhov Advokist: "At the beginning of your upkeep, each player may put two +1/+1 counters on a creature they
//! control. If a player does, creatures that player controls can't attack you or planeswalkers you control until your
//! next turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "OrzhovAdvokist.OrzhovAdvokistCantAttackEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OrzhovAdvokist.OrzhovAdvokistEffect", apply),
    Handler::restriction(CANT_ATTACK, cant_attack_applies, &[Restrict::CantAttack(always_true)]),
];

/// In turn order starting with you, each player may choose a creature they control; then two +1/+1 counters are put
/// on each chosen creature, and each opponent who did so can't attack you or planeswalkers you control until your next
/// turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut order = Vec::new();
    let mut seat = you;
    for _ in 0..game.seats() {
        if !game.player(seat).lost && !order.contains(&seat) {
            order.push(seat);
        }
        seat = game.next_living_seat(seat);
        if order.contains(&seat) {
            break;
        }
    }
    let mut chosen_creatures: Vec<(ObjId, u32, Seat)> = Vec::new();
    for p in order {
        if !choose_use(game, d, p, "Put two +1/+1 counters on a creature you control?")? {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                !game.obj(o).phased_out && game.obj(o).controller == p && game.has_type(o, CardType::Creature)
            })
            .collect();
        let picked = choose_cards(game, d, p, &creatures, &creatures, 0, 1, "to add counters to")?;
        if let Some(&c) = picked.first() {
            if game.obj(c).zone == Zone::Battlefield {
                chosen_creatures.push((c, game.obj(c).zcc, p));
            }
        }
    }
    for &(c, zcc, p) in &chosen_creatures {
        if game.obj(c).zone == Zone::Battlefield && game.obj(c).zcc == zcc {
            add_counters_by(game, c, "+1/+1", 2, Some(p));
        }
    }
    for &(_, _, p) in &chosen_creatures {
        if p == you {
            continue;
        }
        let effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK})).ok()?;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: src,
            controller: you,
            timestamp,
            targets: vec![(Target::Player(p), 0)],
            until_turn_of: Some(you),
            lasting: false,
        });
    }
    Some(())
}

fn cant_attack_applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    cx.target_player(0) == Some(game.obj(attacker).controller) && game.has_type(attacker, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
