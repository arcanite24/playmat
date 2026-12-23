//! Xander's Pact: "Casualty 2. Each opponent exiles the top card of their library. You may cast spells from among
//! those cards this turn. If you cast a spell this way, pay life equal to that spell's mana value rather than pay its
//! mana cost."

use super::*;
use crate::card::{CostDef, ManaCost};
use crate::state::ResolvedStatic;

const CAST_FROM_EXILE: &str = "XandersPact.XandersPactCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("XandersPact.XandersPactExileEffect", apply),
    Handler::as_though(CAST_FROM_EXILE, AsThough::Play(play_for_life)),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut exiled = Vec::new();
    for opp in game.opponents_of(you) {
        if let Some(top) = game.player(opp).library.first().copied() {
            game.move_to(top, Zone::Exile);
            if game.obj(top).zone == Zone::Exile {
                exiled.push((Target::Obj(top), game.obj(top).zcc));
            }
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CAST_FROM_EXILE})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: exiled,
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn play_for_life(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || face.is(CardType::Land) {
        return None;
    }
    cx.targets
        .iter()
        .any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == *zcc)
        .then(|| PlayWay {
            mana: Some(ManaCost::default()),
            costs: vec![CostDef::PayLifeCost { amount: face.mana_value() as i32 }],
        })
}
