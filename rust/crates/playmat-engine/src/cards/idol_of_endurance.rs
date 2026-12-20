//! Idol of Endurance: "When Idol of Endurance enters, exile all creature cards with mana value 3 or less from your
//! graveyard until Idol of Endurance leaves the battlefield. {1}{W}, {T}: Until end of turn, you may cast a creature
//! spell from among the cards exiled with Idol of Endurance without paying its mana cost."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const LEAVE_HANDLER: &str = "IdolOfEndurance.IdolOfEnduranceDelayedTrigger";
const CAST_HANDLER: &str = "IdolOfEndurance.IdolOfEnduranceCastFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("IdolOfEndurance.IdolOfEnduranceExileEffect", exile_all),
    Handler::replacement(
        "IdolOfEndurance.IdolOfEnduranceDelayedTrigger",
        &[EventType::ZoneChange],
        leave_applies,
        leave_replace,
    )
    .lasting(),
    Handler::as_though(
        "IdolOfEndurance.IdolOfEnduranceCastFromExileEffect",
        AsThough::PlayThen(can_cast, cast_one),
    )
    .on_start(save_exiled_cards),
];

/// Exiles all creature cards with mana value 3 or less from your graveyard into this permanent's exile zone and
/// registers a non-stack zone-change hook to return them to their owners' graveyards when it leaves the battlefield.
fn exile_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.is(CardType::Creature) && o.def.mana_value() <= 3
        })
        .collect();
    for &c in &cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(LEAVE_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let r = ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp: game.timestamp(),
        targets: vec![(Target::Obj(src), zcc)],
        until_turn_of: None,
        lasting: true,
    };
    game.card_statics.push(r);
    Some(())
}

/// Matches the exact Idol of Endurance instance leaving the battlefield (if not already triggered).
fn leave_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0
        && ev.from == Some(Zone::Battlefield)
        && ev.to != Some(Zone::Battlefield)
        && ev.target.is_some_and(|t| cx.target_obj(game, 0) == Some(t))
}

/// Returns all cards remaining in this Idol's exile zone to their owners' graveyards without using the stack, then
/// lets Idol's own zone change proceed normally.
fn leave_replace(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    cx.set_left(game, 0);
    let Some((Target::Obj(src), zcc)) = cx.targets.first().copied() else { return false };
    let zone = (src, zcc);
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            game.obj(c).exiled_with == Some(zone)
                || game.exiled_for_source.iter().any(|&(s, z, o)| s == src && z == zcc && o == c)
        })
        .collect();
    for c in cards {
        game.move_to(c, Zone::Graveyard);
    }
    false
}

/// Records the cards currently exiled with this Idol when the activated ability resolves.
fn save_exiled_cards(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let src = cx.source;
    if game.obj(src).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let zcc = game.obj(src).zcc;
    let zone = (src, zcc);
    let targets = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            game.obj(c).exiled_with == Some(zone)
                || game.exiled_for_source.iter().any(|&(s, z, o)| s == src && z == zcc && o == c)
        })
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    Some(targets)
}

/// Lets the controller cast a nonland creature card from this activation's exiled cards without paying its mana cost.
fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if seat != cx.controller
        || o.zone != Zone::Exile
        || !face.is(CardType::Creature)
        || face.is(CardType::Land)
        || !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc)
    {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

/// Consumes one matching activation's cast permission once a creature spell is cast from exile through it.
fn cast_one(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let zcc = game.obj(spell).zcc;
    if let Some(r) = game.card_statics.iter_mut().find(|r| {
        r.source == source
            && r.controller == controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == CAST_HANDLER)
            && r.targets.iter().any(|(t, z)| *t == Target::Obj(spell) && (*z == zcc || *z + 1 == zcc))
    }) {
        r.targets.clear();
    }
    Some(())
}
