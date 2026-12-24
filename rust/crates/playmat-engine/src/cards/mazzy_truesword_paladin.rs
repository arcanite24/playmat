//! Mazzy, Truesword Paladin: "Whenever an enchanted creature attacks one of your opponents, it gets +2/+0 and gains
//! trample until end of turn. Whenever an Aura you control is put into your graveyard from the battlefield, exile
//! it. Until the end of your next turn, you may cast that card."

use super::*;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "MazzyTrueswordPaladin.MazzyPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MazzyTrueswordPaladin.MazzyAttackTriggeredAbility",
        "new AttacksAllTriggeredAbility(new BoostTargetEffect(2, 0, Duration.EndOfTurn), false, new FilterCreaturePermanent(), SetTargetPointer.PERMANENT, false)",
        enchanted_attacks_opponent,
    ),
    Handler::effect("MazzyTrueswordPaladin.MazzyExileEffect", exile_aura),
    Handler::as_though(PLAY_HANDLER, AsThough::Play(can_cast)),
];

fn enchanted_attacks_opponent(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    let enchanted = game.attachments(attacker).any(|a| game.has_subtype(a, "Aura"));
    enchanted && o.attacking_pw.is_none() && o.attacking.is_some_and(|p| p != item.controller)
}

fn exile_aura(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0).or_else(|| cx.item.died.map(|(o, _)| o)) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    let until = game.turn + game.seats() as u32;
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![until.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(card), zcc)],
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let until = u32::try_from(cx.arg_int(0)?).ok()?;
    if game.turn > until {
        return None;
    }
    let o = game.obj(id);
    if seat != cx.controller || o.zone != Zone::Exile || face.is(CardType::Land) {
        return None;
    }
    cx.targets
        .iter()
        .any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc)
        .then(PlayWay::default)
}
