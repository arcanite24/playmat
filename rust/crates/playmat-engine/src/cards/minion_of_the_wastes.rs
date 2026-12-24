//! Minion of the Wastes: "Trample. As Minion of the Wastes enters, pay any amount of life. Minion of the Wastes's
//! power and toughness are each equal to the life paid as it entered."

use super::*;
use crate::card::CostDef;
use crate::state::ResolvedStatic;

const PT_HANDLER: &str = "MinionOfTheWastes.MinionOfTheWastesPtEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MinionOfTheWastes.MinionOfTheWastesEffect", pay_life),
    Handler::continuous(PT_HANDLER, is_this_entering, Layer::SetPt(set_pt)).lasting(),
];

fn pay_life(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let max = game.player(you).life.max(0);
    let mut paid = 0i32;
    if max > 0 {
        let q = Query::Amount { min: 0, max };
        let n = loop {
            match ask(game, d, you, &q) {
                Answer::Int(v) if (0..=max).contains(&v) => break v,
                Answer::Bool(false) | Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if n > 0 && can_pay_cost(game, you, src, &CostDef::PayLifeCost { amount: n }) {
            if !pay_cost(game, d, you, src, &CostDef::PayLifeCost { amount: n }) {
                return None;
            }
            paid = n;
        }
    }
    let zcc = game.obj(src).zcc;
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(PT_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![paid.to_string(), zcc.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: Vec::new(),
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

fn is_this_entering(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(zcc) = cx.arg_int(1) else { return false };
    let o = game.obj(id);
    id == cx.source && o.zone == Zone::Battlefield && o.zcc as i32 == zcc
}

fn set_pt(_game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let n = cx.arg_int(0).unwrap_or(0);
    (n, n)
}
