//! Jacob Hauken, Inspector: "{T}: Draw a card, then exile a card from your hand face down. You may look at that card
//! for as long as it remains exiled."
//! Hauken's Insight: "At the beginning of your upkeep, exile the top card of your library face down. You may look at that
//! card for as long as it remains exiled. Once during each of your turns, you may play a land or cast a spell from
//! among the cards exiled with this permanent without paying its mana cost."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JacobHaukenInspector.JacobHaukenInspectorExileEffect", apply),
    Handler::effect("JacobHaukenInspector.HaukensInsightExileEffect", insight_exile),
    Handler::as_though(
        "JacobHaukenInspector.HaukensInsightPlayEffect",
        AsThough::PlayThen(play_insight, mark_used_insight),
    ),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    dredge_or_draw(game, d, controller, 1);
    let hand = game.player(controller).hand.clone();
    if !hand.is_empty() {
        let rule_text = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, controller, &hand, &hand, 1, 1, &rule_text)?;
        if let Some(&card) = chosen.first() {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                let o = game.obj_mut(card);
                o.exiled_with = Some(cx.source);
                o.exiled_face_down = true;
                o.face_down = true;
            }
        }
    }
    Some(())
}

/// Exiles the top card of the controller's library face down, linked to Hauken's Insight.
fn insight_exile(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(card) = game.player(controller).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some(cx.source);
        o.exiled_face_down = true;
        o.face_down = true;
    }
    Some(())
}

/// Once during each of the controller's turns, allows playing a land or casting a spell from among cards exiled with
/// this permanent without paying its mana cost.
fn play_insight(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let zcc = game.obj(cx.source).zcc;
    if game.obj(id).exiled_with != Some((cx.source, zcc)) {
        return None;
    }
    let key = format!("haukens_insight:{zcc}");
    if game.get_turn_watch(&key, cx.source) > 0 {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

/// Marks Hauken's Insight's once-per-turn play permission as used for this turn.
fn mark_used_insight(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, _card: ObjId) -> Option<()> {
    let zcc = game.obj(source).zcc;
    let key = format!("haukens_insight:{zcc}");
    game.inc_turn_watch(&key, source, 1);
    Some(())
}
