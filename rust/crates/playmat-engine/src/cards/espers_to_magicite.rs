//! Espers to Magicite: "Exile each opponent's graveyard. When you do, choose up to one target creature card exiled
//! this way. Create a token that's a copy of that card, except it's an artifact and it loses all other card types."

use super::*;

const TOKEN_HANDLER: &str = "EspersToMagicite.EspersToMagiciteTokenEffect";
const NEVER_PRED: &str = "EspersToMagicite.NeverPredicate";
const EXILED_CREATURE_PRED: &str = "EspersToMagicite.ExiledCreaturePredicate";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EspersToMagicite.EspersToMagiciteExileEffect", exile),
    Handler::effect(TOKEN_HANDLER, create_token),
    Handler::predicate(NEVER_PRED, never),
    Handler::predicate(EXILED_CREATURE_PRED, exiled_creature),
];

/// Exiles each opponent's graveyard into this spell's exile zone and fires a reflexive trigger targeting up to one
/// creature card exiled this way.
fn exile(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(you) {
        cards.extend(game.player(opp).graveyard.iter().copied());
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
        }
    }
    let target: TargetDef = serde_json::from_value(serde_json::json!({
        "class": "TargetCardInGraveyard",
        "min": 0,
        "max": 1,
        "filter": [{"p": "card", "handler": NEVER_PRED}],
        "exiled": [{"p": "card", "handler": EXILED_CREATURE_PRED}],
    }))
    .ok()?;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": TOKEN_HANDLER})).ok()?;
    let delayed = Delayed {
        rule: "choose up to one target creature card exiled this way. Create a token that's a copy of that card, \
               except it's an artifact and it loses all other card types."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Creates a token copy of the targeted exiled creature card, except it is only an artifact.
fn create_token(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    token_copy_modified(game, d, card, cx.controller(), 1, &|def: &mut CardDef| {
        def.types = vec![CardType::Artifact];
    });
    (!d.stopped()).then_some(())
}

/// Matches no graveyard cards so `TargetCardInGraveyard` selects only from its `exiled` filter.
fn never(_game: &Game, _you: Seat, _source: Option<ObjId>, _id: ObjId) -> bool {
    false
}

/// Matches creature cards currently in exile that were exiled by this spell's exile zone.
fn exiled_creature(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let o = game.obj(id);
    let zcc = game.obj(src).zcc;
    o.zone == Zone::Exile
        && o.exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc))
        && o.def.types.contains(&CardType::Creature)
}
