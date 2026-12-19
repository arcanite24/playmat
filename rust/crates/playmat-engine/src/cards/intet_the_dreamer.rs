//! Intet, the Dreamer: "Whenever Intet, the Dreamer deals combat damage to a player, you may pay {2}{U}. If you do,
//! exile the top card of your library face down. You may look at that card for as long as it remains exiled. You may
//! play that card without paying its mana cost for as long as Intet remains on the battlefield."

use super::*;
use crate::state::{LookedAt, ResolvedStatic};

const PLAY_AS_THOUGH: &str = "IntetTheDreamer.IntetTheDreamerAsThoughEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("IntetTheDreamer.IntetTheDreamerExileEffect", apply),
    Handler::as_though(PLAY_AS_THOUGH, AsThough::Play(play_exiled)).lasting(),
];

/// Exiles the top card of the controller's library face down linked to Intet, lets the controller look at it, and
/// registers a lasting `AsThough::Play` static allowing the controller to play it without paying its mana cost while
/// Intet remains on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let card_zcc = {
        let o = game.obj_mut(card);
        o.face_down = true;
        o.exiled_face_down = true;
        o.exiled_with = Some((src, src_zcc));
        o.zcc
    };
    game.exiled_for_source.push((src, src_zcc, card));
    game.looked_at.push(LookedAt {
        viewer: you,
        source: src,
        zcc: src_zcc,
        bare: true,
        cards: vec![card],
    });
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PLAY_AS_THOUGH})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(card), card_zcc), (Target::Obj(src), src_zcc)],
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

/// Allows playing the linked exiled card without paying its mana cost for as long as Intet remains on the battlefield
/// (even if another player gains control of Intet).
fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    if cx.target_obj(game, 0) != Some(id) || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let intet = cx.target_obj(game, 1)?;
    if game.obj(intet).zone != Zone::Battlefield {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}
