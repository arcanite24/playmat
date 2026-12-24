//! Mari, the Killing Quill: "Whenever a creature an opponent controls dies, exile it with a hit counter on it.
//! Assassins, Mercenaries, and Rogues you control have deathtouch and 'Whenever this creature deals combat damage
//! to a player, you may remove a hit counter from a card that player owns in exile. If you do, draw a card and
//! create two Treasure tokens.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MariTheKillingQuill.MariTheKillingQuillCreatureDiesAbility",
        "new DiesCreatureTriggeredAbility(new MariTheKillingQuillExileCreatureEffect(), false, StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE, true)",
        opponent_creature_died,
    ),
    Handler::effect("MariTheKillingQuill.MariTheKillingQuillExileCreatureEffect", exile_with_hit),
    Handler::effect("MariTheKillingQuill.MariTheKillingQuillDealsDamageEffect", deals_damage)
        .tokens(&["TreasureToken"]),
];

fn opponent_creature_died(_game: &Game, item: &StackItem) -> bool {
    item.died.is_some_and(|(_, ctrl)| ctrl != item.controller)
}

fn exile_with_hit(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((card, _)) = cx.item.died else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Graveyard && !game.obj(card).token {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).add_counters("hit", 1);
        }
    }
    Some(())
}

fn deals_damage(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let pool: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.owner == opp && !o.face_down && o.counter("hit") > 0
        })
        .collect();
    if pool.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Remove a hit counter from a card that player owns in exile?")? {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &pool, &pool, 1, 1, "card in exile to remove a hit counter from")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Exile && game.obj(card).counter("hit") > 0 {
        game.obj_mut(card).add_counters("hit", -1);
        draw(game, you, 1);
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 2);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
