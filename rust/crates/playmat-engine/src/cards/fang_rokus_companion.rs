//! Fang, Roku's Companion:
//! - "Flying"
//! - "Whenever Fang attacks, another target legendary creature you control gets +X/+0 until end of turn, where X is
//!   Fang's power."
//! - "When Fang dies, if he wasn't a Spirit, return this card to the battlefield under your control. He's a Spirit in
//!   addition to his other types."

use super::*;
use crate::state::ResolvedStatic;

const SPIRIT_TYPE: &str = "FangRokusCompanion.FangSpiritType";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FangRokusCompanion.FangRokusCompanionTriggeredAbility",
        "new DiesSourceTriggeredAbility(new FangRokusCompanionReturnEffect(), false)",
        was_not_spirit,
    ),
    Handler::effect("FangRokusCompanion.FangRokusCompanionReturnEffect", return_as_spirit),
    Handler::continuous(SPIRIT_TYPE, affects_target, Layer::Type(add_spirit)).lasting(),
];

fn was_not_spirit(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let o = game.obj(item.card);
    let def = o.lki_def.as_deref().unwrap_or(&o.def);
    !def.all_creature_types && !def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Spirit"))
}

fn return_as_spirit(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let you = cx.controller();
    if game.obj(src).zone != Zone::Graveyard {
        return Some(());
    }
    let was = game.obj(src);
    let def = was.lki_def.as_deref().unwrap_or(&was.def);
    if def.all_creature_types || def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Spirit")) {
        return Some(());
    }
    game.move_to(src, Zone::Battlefield);
    if game.obj(src).zone == Zone::Battlefield {
        game.obj_mut(src).controller = you;
        let zcc = game.obj(src).zcc;
        if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(SPIRIT_TYPE)) {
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
                controller: you,
                timestamp,
                targets: vec![(Target::Obj(src), zcc)],
                until_turn_of: None,
                lasting: true,
            });
        }
    }
    Some(())
}

fn affects_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn add_spirit(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Spirit".to_string()]
}
