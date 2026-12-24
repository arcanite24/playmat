//! Immortal Obligation: "Return target creature card from an opponent's graveyard to the battlefield under their control
//! with a duty counter on it. For as long as that creature has a duty counter on it, it is goaded, can't attack you
//! or a permanent you control, and can't block creatures you control."

use super::*;
use crate::card::PutCards;
use crate::state::ResolvedStatic;

const GOAD_HANDLER: &str = "ImmortalObligation.ImmortalObligationGoadEffect";
const RESTRICT_HANDLER: &str = "ImmortalObligation.ImmortalObligationRestrictionEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ImmortalObligation.ImmortalObligationEffect", apply),
    Handler::requirement(GOAD_HANDLER, has_duty, &[Require::MustAttack(always_true)]).lasting(),
    Handler::restriction(
        RESTRICT_HANDLER,
        has_duty,
        &[Restrict::CantAttack(cant_attack), Restrict::CantBlock(cant_block)],
    )
    .lasting(),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    let next_zcc = game.obj(card).zcc + 1;

    let goad_handler: StaticHandler = serde_json::from_value(serde_json::json!(GOAD_HANDLER)).ok()?;
    let goad_effect = EffectDef::CardStatic {
        handler: goad_handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let ts1 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: goad_effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts1,
        targets: vec![(Target::Obj(card), next_zcc)],
        until_turn_of: None,
        lasting: true,
    });

    let restrict_handler: StaticHandler = serde_json::from_value(serde_json::json!(RESTRICT_HANDLER)).ok()?;
    let restrict_effect = EffectDef::CardStatic {
        handler: restrict_handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let ts2 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: restrict_effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts2,
        targets: vec![(Target::Obj(card), next_zcc)],
        until_turn_of: None,
        lasting: true,
    });

    if !put_cards(game, d, owner, &[card], PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        add_entering_counters_by(game, card, "duty", 1, Some(you));
    }
    Some(())
}

fn has_duty(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx.target_obj(game, 0) == Some(id)
        && game.obj(id).counter("duty") > 0
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn cant_attack(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.seats() == 2 && game.obj(id).controller != cx.controller
}

fn cant_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    game.obj(attacker).controller == cx.controller
}
