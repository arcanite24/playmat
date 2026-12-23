//! Orim's Chant: "Kicker {W}. Target player can't cast spells this turn. If Orim's Chant was kicked, creatures can't
//! attack this turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "OrimsChant.OrimsChantCantAttackEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::rule("OrimsChant.OrimsChantCantCastEffect", Rule::CantCast(target_cant_cast)),
    Handler::effect("OrimsChant.OrimsChantEffect", maybe_cant_attack),
    Handler::restriction(CANT_ATTACK, is_creature, &[Restrict::CantAttack(always_true)]),
];

fn target_cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &crate::card::CardDef) -> bool {
    cx.target_player(0) == Some(seat)
}

fn is_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn maybe_cant_attack(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.kicked {
        let handler: StaticHandler = serde_json::from_value(serde_json::json!(CANT_ATTACK)).ok()?;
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
            targets: Vec::new(),
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}
