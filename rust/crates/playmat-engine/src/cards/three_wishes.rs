//! Three Wishes: "Exile the top three cards of your library face down. You may look at those cards for as long as
//! they remain exiled. Until your next turn, you may play those cards. At the beginning of your next upkeep, put any
//! of those cards you didn't play into your graveyard."

use super::*;
use crate::state::{DelayedTrigger, LookedAt, ResolvedStatic};

const PLAY_HANDLER: &str = "ThreeWishes.ThreeWishesPlayFromExileEffect";
const UPKEEP_TRIGGER: &str = "ThreeWishes.ThreeWishesUpkeepTrigger";
const PUT_GY: &str = "ThreeWishes.ThreeWishesPutIntoGraveyardEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ThreeWishes.ThreeWishesExileEffect", exile_top_three),
    Handler::effect(PUT_GY, put_into_graveyard),
    Handler::trigger(
        UPKEEP_TRIGGER,
        "new BeginningOfUpkeepTriggeredAbility(new ThreeWishesPutIntoGraveyardEffect(), TargetController.YOU, false)",
        is_your_upkeep,
    ),
    Handler::as_though(PLAY_HANDLER, AsThough::Play(play_exiled)),
    Handler::continuous(
        "ThreeWishes.ThreeWishesLookAtCardEffect",
        never_affects,
        Layer::Ability(no_abilities),
    )
    .in_any_zone(),
];

fn exile_top_three(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let top: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    let mut exiled = Vec::new();
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let zcc = {
                let o = game.obj_mut(card);
                o.face_down = true;
                o.exiled_face_down = true;
                o.exiled_with = Some((src, src_zcc));
                o.zcc
            };
            game.exiled_for_source.push((src, src_zcc, card));
            exiled.push((card, zcc));
        }
    }
    if !exiled.is_empty() {
        game.looked_at.push(LookedAt {
            viewer: you,
            source: src,
            zcc: src_zcc,
            bare: true,
            cards: exiled.iter().map(|(c, _)| *c).collect(),
        });
        let play_effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PLAY_HANDLER})).ok()?;
        let ts = game.timestamp();
        let targets: Vec<(Target, u32)> = exiled.iter().map(|(c, z)| (Target::Obj(*c), *z)).collect();
        game.card_statics.push(ResolvedStatic {
            effect: play_effect,
            source: src,
            controller: you,
            timestamp: ts,
            targets,
            until_turn_of: Some(you),
            lasting: true,
        });
        let ability: AbilityDef = serde_json::from_value(serde_json::json!({
            "class": "TriggeredAbility",
            "on": {"e": "step_begins", "step": "upkeep", "who": "you", "command": true},
            "check": UPKEEP_TRIGGER,
            "effects": [{"class": "CardEffect", "handler": PUT_GY}],
            "optional": false,
            "rule": "At the beginning of your next upkeep, At the beginning of your next upkeep, put any of those cards you didn't play into your graveyard."
        }))
        .ok()?;
        let mut def = (*game.obj(src).def).clone();
        def.abilities = vec![ability];
        let holder = game.create_obj(Arc::new(def), you, Zone::Command);
        game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
        game.delayed_triggers.push(DelayedTrigger {
            holder,
            source: cx.source,
            targets: vec![exiled.iter().map(|(c, _)| Target::Obj(*c)).collect()],
            target_zcc: vec![exiled.iter().map(|(_, z)| *z).collect()],
            end_of_turn: false,
            until_end_of_next_turn: None,
            until_your_next_turn: None,
            once: true,
        });
    }
    Some(())
}

fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    (0..cx.targets.len())
        .any(|i| cx.target_obj(game, i) == Some(id))
        .then(PlayWay::default)
}

fn is_your_upkeep(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    game.active == Some(item.controller)
}

fn put_into_graveyard(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for (ts, zs) in cx.item.targets.iter().zip(cx.item.target_zcc.iter()) {
        for (t, z) in ts.iter().zip(zs.iter()) {
            if let Target::Obj(c) = *t {
                let o = game.obj(c);
                if o.zone == Zone::Exile && o.zcc == *z {
                    game.move_to(c, Zone::Graveyard);
                }
            }
        }
    }
    Some(())
}

fn never_affects(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    false
}

fn no_abilities(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
