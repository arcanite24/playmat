//! Fire Lord Ozai: "Whenever Fire Lord Ozai attacks, you may sacrifice another creature. If you do, add an amount of
//! {R} equal to the sacrificed creature's power. Until end of combat, you don't lose this mana as steps end.
//! {6}: Exile the top card of each opponent's library. Until end of turn, you may play one of those cards without
//! paying its mana cost."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const PLAY_ONE_FREE: &str = "FireLordOzai.FireLordOzaiPlayOneFreeEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FireLordOzai.FireLordOzaiSacrificeEffect", apply),
    Handler::effect("FireLordOzai.FireLordOzaiCastEffect", exile_and_allow),
    Handler::as_though(PLAY_ONE_FREE, AsThough::Play(play_one_free)),
];

fn exile_and_allow(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut exiled = Vec::new();
    for opp in game.opponents_of(you) {
        if let Some(top) = game.player(opp).library.first().copied() {
            game.move_to(top, Zone::Exile);
            if game.obj(top).zone == Zone::Exile {
                exiled.push((Target::Obj(top), game.obj(top).zcc));
            }
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PLAY_ONE_FREE})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: exiled,
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn play_one_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    // Permission lasts until one of the cards from this activation leaves exile.
    let all_still_exiled = cx
        .targets
        .iter()
        .all(|(t, zcc)| matches!(t, Target::Obj(o) if game.obj(*o).zone == Zone::Exile && game.obj(*o).zcc == *zcc));
    if !all_still_exiled {
        return None;
    }
    cx.targets
        .iter()
        .any(|(t, _)| *t == Target::Obj(id))
        .then(|| PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

/// Optionally sacrifices another creature you control and adds that much red mana that persists until end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let cands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| p != src && game.obj(p).controller == controller && game.has_type(p, CardType::Creature))
        .collect();
    let chosen = choose_cards(game, d, controller, &cands, &cands, 0, 1, &item_rule(game, cx.item))?;
    let Some(p) = chosen.first().copied() else {
        return Some(());
    };
    if game.obj(p).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(p).zcc;
    let power = game.power_toughness(p).0;
    sacrifice(game, p);
    if game.obj(p).zone == Zone::Battlefield && game.obj(p).zcc == zcc {
        return Some(());
    }
    if power > 0 {
        let amount = power as u32;
        let player = game.player_mut(controller);
        player.mana_pool.colored[Color::R.index()] += amount;
        player.combat_red += amount;
    }
    Some(())
}
