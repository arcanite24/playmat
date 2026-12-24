//! Balefang the Unslayable: "Flying, trample, protection from Angels and from Archons. Players can't gain life.
//! When Balefang enters, target opponent creates a tapped Baneslayer Angel token. The token is goaded for the rest of
//! the game."

use super::*;
use crate::state::ResolvedStatic;

const GOAD_FOREVER: &str = "BalefangTheUnslayable.BalefangGoadEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BalefangTheUnslayable.BalefangTheUnslayableEffect", apply)
        .tokens(&["BaneslayerAngelToken"]),
    Handler::requirement(GOAD_FOREVER, goad_applies, &[Require::MustAttack(always_true)])
        .lasting(),
];

fn goad_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let before = game.battlefield.to_vec();
    let e = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(1),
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
    cx.run_as(game, d, &[e], opp);
    let created: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token)
        .collect();
    if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(GOAD_FOREVER)) {
        for id in created {
            let zcc = game.obj(id).zcc;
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
                source: cx.source_id(),
                controller: cx.controller(),
                timestamp: ts,
                targets: vec![(Target::Obj(id), zcc)],
                until_turn_of: None,
                lasting: true,
            });
        }
    }
    Some(())
}
