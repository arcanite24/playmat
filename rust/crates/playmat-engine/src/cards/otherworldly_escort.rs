//! Otherworldly Escort: "When this creature dies, if it's not a Spirit, return it to the battlefield under its owner's
//! control with four charge counters on it. It's a Spirit Detective."

use super::*;
use crate::state::ResolvedStatic;

const CONTINUOUS: &str = "OtherworldlyEscort.OtherworldlyEscortSubtypeEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OtherworldlyEscort.OtherworldlyEscortReturnEffect", apply),
    Handler::continuous(CONTINUOUS, is_returned, Layer::SetSubTypes(set_subtypes)),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    if o.zone != Zone::Graveyard || o.zcc != cx.source.1 {
        return Some(());
    }
    let owner = o.owner;
    let next_zcc = o.zcc + 1;
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(CONTINUOUS)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: cx.controller(),
        timestamp,
        targets: vec![(Target::Obj(src), next_zcc)],
        until_turn_of: None,
        lasting: true,
    });
    put_onto_battlefield(game, d, src, owner);
    if game.obj(src).zone == Zone::Battlefield && game.obj(src).zcc == next_zcc {
        add_counters_by(game, src, "charge", 4, Some(cx.controller()));
    }
    Some(())
}

fn is_returned(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn set_subtypes(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<String>> {
    Some(vec!["Spirit".into(), "Detective".into()])
}
