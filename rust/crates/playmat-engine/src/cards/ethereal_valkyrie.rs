//! Ethereal Valkyrie: "Flying. Whenever Ethereal Valkyrie enters or attacks, draw a card, then exile a card from your
//! hand face down. It becomes foretold. Its foretell cost is its mana cost reduced by {2}."

use super::*;
use crate::state::ResolvedStatic;

const PLAY_FORETOLD: &str = "EtherealValkyrie.EtherealValkyriePlayForetold";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EtherealValkyrie.EtherealValkyrieEffect", apply),
    Handler::as_though(PLAY_FORETOLD, AsThough::Play(play_foretold)).lasting(),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw_one(game, you, &[]);
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &hand,
        &hand,
        1,
        1,
        "a card to exile face down; it becomes foretold",
    )?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let turn = game.turn;
    let card_zcc = {
        let o = game.obj_mut(card);
        o.face_down = true;
        o.exiled_face_down = true;
        o.foretold_turn = Some(turn);
        o.zcc
    };
    if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(PLAY_FORETOLD)) {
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
            targets: vec![(Target::Obj(card), card_zcc)],
            until_turn_of: None,
            lasting: true,
        });
    }
    Some(())
}

fn play_foretold(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let matches = cx
        .targets
        .iter()
        .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc));
    if !matches {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile || o.foretold_turn.is_none_or(|t| t == game.turn) {
        return None;
    }
    if face.is(CardType::Land) {
        return None;
    }
    let mut cost = face.printed_cost.clone()?;
    cost.generic = cost.generic.saturating_sub(2);
    Some(PlayWay { mana: Some(cost), costs: Vec::new() })
}
