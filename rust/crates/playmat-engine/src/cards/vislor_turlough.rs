//! Vislor Turlough: "Deal with the Black Guardian -- When Vislor Turlough enters, you may have an opponent gain
//! control of it. If you do, it's goaded for as long as they control it. At the beginning of your end step, draw a
//! card, then you lose life equal to the number of cards in your hand. Doctor's companion."

use super::*;
use crate::state::{ControlChange, ControlUntil, ResolvedStatic};

const GOAD_HANDLER: &str = "VislorTurlough.VislorTurloughGoadEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VislorTurlough.VislorTurloughEffect", apply),
    Handler::requirement(
        "VislorTurlough.VislorTurloughGoadEffect",
        goad_applies,
        &[Require::MustAttack(always_true)],
    )
    .lasting(),
];

fn goad_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && cx.target_player(1) == Some(game.obj(id).controller)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

/// Gives control of Vislor Turlough to a chosen opponent and marks it goaded while they control it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let opps: Vec<Seat> = game.opponents_of(you);
    if opps.is_empty() {
        return Some(());
    }
    let opp = if opps.len() == 1 && !game.player(you).auto_target_off {
        opps[0]
    } else {
        let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, you, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let zcc = game.obj(src).zcc;
    let before = game.obj(src).controller;
    game.control_changes.push(ControlChange {
        target: src,
        zcc,
        to: opp,
        before,
        until: ControlUntil::Forever,
    });
    refresh_control(game);
    if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(GOAD_HANDLER)) {
        let effect = EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        };
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: src,
            controller: you,
            timestamp: ts,
            targets: vec![(Target::Obj(src), zcc), (Target::Player(opp), 0)],
            until_turn_of: None,
            lasting: true,
        });
    }
    Some(())
}
