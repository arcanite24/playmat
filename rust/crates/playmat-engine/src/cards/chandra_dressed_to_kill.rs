//! Chandra, Dressed to Kill:
//! - "+1: Add {R}. Chandra, Dressed to Kill deals 1 damage to up to one target player or planeswalker."
//! - "+1: Exile the top card of your library. If it's red, you may cast it this turn."
//! - "-7: Exile the top five cards of your library. You may cast red spells from among them this turn. You get an
//!   emblem with 'Whenever you cast a red spell, this emblem deals X damage to any target, where X is the amount of
//!   mana spent to cast that spell.'"

use super::*;
use crate::state::ResolvedStatic;

const PLAY_RED: &str = "ChandraDressedToKill.ChandraDressedToKillPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChandraDressedToKill.ChandraDressedToKillExile1Effect", exile_one),
    Handler::effect("ChandraDressedToKill.ChandraDressedToKillExile5Effect", exile_five),
    Handler::as_though(PLAY_RED, AsThough::Play(play_red)),
    Handler::effect("ChandraDressedToKillEmblem.ChandraDressedToKillEmblemEffect", emblem_damage),
];

fn exile_one(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let turn = game.turn;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && game.colors(card).contains(&Color::R) {
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.cast_only = true;
    }
    Some(())
}

fn exile_five(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut exiled: Vec<(Target, u32)> = Vec::new();
    for card in cards {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let zcc = game.obj(card).zcc;
            exiled.push((Target::Obj(card), zcc));
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(PLAY_RED)) {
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
            source: cx.source_id(),
            controller: you,
            timestamp,
            targets: exiled,
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

fn play_red(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || face.is(CardType::Land) {
        return None;
    }
    let matches = cx
        .targets
        .iter()
        .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc));
    if !matches || game.obj(id).zone != Zone::Exile {
        return None;
    }
    face.colors.contains(&Color::R).then(PlayWay::default)
}

fn emblem_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell_id) = cx.item.cast_spell else {
        return Some(());
    };
    let mana_paid = game.obj(spell_id).mana_spent as i32;
    if mana_paid > 0 {
        if let Some(target) = cx.target(0) {
            deal_damage(game, cx.source_id(), target, mana_paid, false);
        }
    }
    Some(())
}
