//! Lara Croft, Tomb Raider: "Whenever Lara Croft attacks, exile up to one target legendary artifact card or legendary
//! land card from a graveyard and put a discovery counter on it. You may play a card from exile with a discovery
//! counter on it this turn. Raid - At end of combat on your turn, if you attacked this turn, create a Treasure token."

use super::*;

const CAST_EFFECT: &str = "LaraCroftTombRaider.LaraCroftTombRaiderCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LaraCroftTombRaider.LaraCroftTombRaiderExileEffect", apply),
    Handler::as_though(
        "LaraCroftTombRaider.LaraCroftTombRaiderCastEffect",
        AsThough::PlayThen(can_play_discovery, consume_discovery),
    ),
    Handler::trigger(
        "LaraCroftTombRaider.LaraCroftTombRaiderTriggeredAbility",
        "new EndOfCombatTriggeredAbility(new CreateTokenEffect(new TreasureToken()), false)",
        raid_end_of_combat,
    ),
];

/// Exiles the targeted card from a graveyard and puts a discovery counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    game.move_to(card, Zone::Exile);
    add_counters_by(game, card, "discovery", 1, Some(cx.controller()));
    Some(())
}

/// Allows playing a card from exile with a discovery counter on it while this turn's permission has not been used.
fn can_play_discovery(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    if game.obj(id).counter("discovery") <= 0 || cx.left(game, 1) <= 0 {
        return None;
    }
    Some(PlayWay::default())
}

/// Consumes one resolved permission after a discovery-counter card is played from exile.
fn consume_discovery(
    game: &mut Game,
    _d: &mut dyn Decider,
    source: ObjId,
    controller: Seat,
    _card: ObjId,
) -> Option<()> {
    let found = game.card_statics.iter().find_map(|r| {
        if r.source == source
            && r.controller == controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == CAST_EFFECT)
        {
            let left = game
                .static_amounts
                .iter()
                .find(|(o, t, _)| *o == r.source && *t == r.timestamp)
                .map_or(1, |(_, _, n)| *n);
            if left > 0 {
                return Some((r.source, r.timestamp));
            }
        }
        None
    });
    if let Some((o, t)) = found {
        match game.static_amounts.iter_mut().find(|(id, ts, _)| *id == o && *ts == t) {
            Some(entry) => entry.2 = 0,
            None => game.static_amounts.push((o, t, 0)),
        }
    }
    Some(())
}

/// Triggers at end of combat on your turn if you attacked this turn.
fn raid_end_of_combat(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.active == Some(item.controller) && game.player(item.controller).attacked
}
