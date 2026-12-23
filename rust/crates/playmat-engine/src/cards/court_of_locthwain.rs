//! Court of Locthwain: "At the beginning of your upkeep, exile the top card of target opponent's library. You may play
//! that card for as long as it remains exiled, and mana of any type can be spent to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CourtOfLocthwain.CourtOfLocthwainFirstEffect", apply),
    Handler::effect("CourtOfLocthwain.CourtOfLocthwainSecondEffect", allow_free_cast),
    Handler::as_though(
        "CourtOfLocthwain.CourtOfLocthwainCastForFreeEffect",
        AsThough::PlayThen(can_cast_free, cast_one),
    ),
];

fn allow_free_cast(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let targets: Vec<(Target, u32)> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.zone == Zone::Exile && o.exiled_with == Some((src, src_zcc))
        })
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let handler: StaticHandler =
        serde_json::from_value(serde_json::json!("CourtOfLocthwain.CourtOfLocthwainCastForFreeEffect")).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let ts = game.timestamp();
    game.card_statics.push(crate::state::ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp: ts,
        targets,
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn can_cast_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || face.is(CardType::Land) {
        return None;
    }
    let o = game.obj(id);
    (o.zone == Zone::Exile && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc))
        .then(|| PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

fn cast_one(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let zcc = game.obj(spell).zcc;
    if let Some(r) = game.card_statics.iter_mut().find(|r| {
        r.source == source
            && r.controller == controller
            && matches!(
                &r.effect,
                EffectDef::CardStatic { handler, .. }
                    if handler.java() == "CourtOfLocthwain.CourtOfLocthwainCastForFreeEffect"
            )
            && r.targets.iter().any(|(t, z)| *t == Target::Obj(spell) && (*z == zcc || *z + 1 == zcc))
    }) {
        r.targets.clear();
    }
    Some(())
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let Some(card) = game.player(opp).library.first().copied() else {
        return Some(());
    };
    let controller = cx.controller();
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some(cx.source);
        o.may_play = Some((controller, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.any_mana = true;
    }
    Some(())
}
