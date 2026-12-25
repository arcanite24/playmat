//! Gix, Yawgmoth Praetor: "Whenever a creature deals combat damage to one of your opponents, its controller may pay 1
//! life. If they do, they draw a card. {4}{B}{B}{B}, Discard X cards: Exile the top X cards of target opponent's
//! library. You may play lands and cast spells from among cards exiled this way without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GixYawgmothPraetor.GixYawgmothPraetorTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new GixYawgmothPraetorDrawEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PLAYER, true, false, TargetController.OPPONENT)",
        any_batch,
    ),
    Handler::effect("GixYawgmothPraetor.GixYawgmothPraetorDrawEffect", may_pay_draw),
    Handler::effect("GixYawgmothPraetor.GixYawgmothPraetorExileEffect", exile_and_play),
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
        dredge_or_draw(game, d, p, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Exiles the top X cards of target opponent's library, then immediately runs
/// `CardUtil.castMultipleWithAttributeForFree(..., FILTER_CARD, Integer.MAX_VALUE, null, true)`.
fn exile_and_play(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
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
    for &card in &top {
        game.move_to(card, Zone::Exile);
    }
    let mut cards: Vec<ObjId> = top.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    if cards.is_empty() {
        return Some(());
    }
    let playable = |game: &Game, cards: &[ObjId]| -> Vec<ObjId> {
        let can_land = game.active == Some(you)
            && game.player(you).lands_played < lands_per_turn(game, you)
            && !cards::cant_play_lands(game, you);
        cards
            .iter()
            .copied()
            .filter(|&c| {
                if game.obj(c).zone != Zone::Exile {
                    return false;
                }
                if game.obj(c).is(CardType::Land) {
                    can_land || game.obj(c).def.back.as_ref().is_some_and(|b| !b.is(CardType::Land))
                } else {
                    true
                }
            })
            .collect()
    };
    let max = cards.len();
    let mut cast_count = 0;
    if playable(game, &cards).is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    loop {
        let options = playable(game, &cards);
        let card = match options.len() {
            0 => None,
            1 => Some(options[0]),
            _ => choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first().copied(),
        };
        let mut played = false;
        if let Some(card) = card {
            let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &message)? {
                played = if game.obj(card).is(CardType::Land) {
                    if game.active == Some(you)
                        && game.player(you).lands_played < lands_per_turn(game, you)
                        && !cards::cant_play_lands(game, you)
                    {
                        enter_battlefield(game, d, card, you, false);
                        game.player_mut(you).lands_played += 1;
                        note(game, EventKind::Land, Some(you), Some(card), None, 0);
                        true
                    } else {
                        false
                    }
                } else {
                    cast_free(game, d, you, card)
                };
                if d.stopped() {
                    return None;
                }
            }
        }
        cards.retain(|&c| game.obj(c).zone == Zone::Exile);
        if cards.is_empty() || playable(game, &cards).is_empty() {
            break;
        }
        if played {
            cast_count += 1;
            if cast_count >= max {
                break;
            }
        } else {
            let message = format!("You can cast {} more spells for free. Continue casting?", max - cast_count);
            if !choose_use(game, d, you, &message)? {
                break;
            }
        }
    }
    Some(())
}
