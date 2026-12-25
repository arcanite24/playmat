//! Gix, Yawgmoth Praetor: "Whenever a creature deals combat damage to one of your opponents, its controller may pay 1
//! life. If they do, they draw a card. {4}{B}{B}{B}, Discard X cards: Exile the top X cards of target opponent's
//! library. You may play lands and cast spells from among cards exiled this way without paying their mana costs."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "GixYawgmothPraetor.GixPlayExiled";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GixYawgmothPraetor.GixYawgmothPraetorTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new GixYawgmothPraetorDrawEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PLAYER, true, false, TargetController.OPPONENT)",
        any_batch,
    ),
    Handler::effect("GixYawgmothPraetor.GixYawgmothPraetorDrawEffect", may_pay_draw),
    Handler::effect("GixYawgmothPraetor.GixYawgmothPraetorExileEffect", exile_and_play),
    Handler::as_though("GixYawgmothPraetor.GixPlayExiled", AsThough::Play(play_exiled)).lasting(),
];

fn may_pay_draw(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    if game.player(p).lost {
        return Some(());
    }
    let life_cost = CostDef::PayLifeCost { amount: 1 };
    if !can_pay_cost(game, p, cx.source_id(), &life_cost) {
        return Some(());
    }
    if choose_use(game, d, p, "Pay 1 life and draw a card?")? {
        lose_life(game, p, 1);
        draw(game, p, 1);
    }
    Some(())
}

fn exile_and_play(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let n = cx.item.x.max(0) as usize;
    if n == 0 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(opp).library.iter().copied().take(n).collect();
    if top.is_empty() {
        return Some(());
    }
    let mut exiled = Vec::new();
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let zcc = game.obj(card).zcc;
            exiled.push((Target::Obj(card), zcc));
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let handler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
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
        controller: cx.controller(),
        timestamp,
        targets: exiled,
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let zcc = game.obj(id).zcc;
    if !cx.targets.iter().any(|&(t, z)| t == Target::Obj(id) && z == zcc) {
        return None;
    }
    if face.types.contains(&CardType::Land) {
        return Some(PlayWay::default());
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}
