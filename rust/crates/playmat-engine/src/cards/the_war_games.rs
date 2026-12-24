//! The War Games: "I -- Each player creates three tapped 1/1 white Warrior creature tokens. The tokens are goaded
//! for as long as The War Games remains on the battlefield. II, III -- Put a +1/+1 counter on each Warrior
//! creature. IV -- You may exile a nontoken creature you control. When you do, exile all Warriors."

use super::*;
use crate::state::ResolvedStatic;

const GOAD_REQ: &str = "TheWarGames.TheWarGamesGoadEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheWarGames.TheWarGamesEffect", apply).tokens(&["WarriorToken"]),
    Handler::requirement(
        GOAD_REQ,
        applies,
        &[Require::MustAttack(always_true), Require::MustAttackPlayer(must_attack_other)],
    ),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let token = cx.tokens[0].clone();
    let before = game.objs.len();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let e = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(3),
            tapped_and_attacking: false,
            tapped: true,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        cx.run_as(game, d, &[e], p);
        if d.stopped() {
            return None;
        }
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let mut targets = vec![(Target::Obj(cx.source_id()), cx.source.1)];
    for i in before..game.objs.len() {
        let id = ObjId(i as u32);
        let o = game.obj(id);
        if o.token && o.zone == Zone::Battlefield {
            targets.push((Target::Obj(id), o.zcc));
        }
    }
    if targets.len() <= 1 {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": GOAD_REQ
    }))
    .ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts,
        targets,
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if cx.target_obj(game, 0) != Some(cx.source) || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    if game.obj(id).zone != Zone::Battlefield {
        return false;
    }
    (1..cx.targets.len()).any(|i| cx.target_obj(game, i) == Some(id))
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn must_attack_other(game: &Game, cx: &StaticCx, id: ObjId) -> Option<Seat> {
    let ctrl = game.obj(id).controller;
    if game.seats() <= 2 {
        return None;
    }
    game.living_seats()
        .into_iter()
        .find(|&s| s != ctrl && s != cx.controller)
}
