//! Emrakul's Evangel: "{T}, Sacrifice Emrakul's Evangel and any number of other non-Eldrazi creatures: Create a 3/2
//! colorless Eldrazi Horror creature token for each creature sacrificed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("EmrakulsEvangel.EmrakulsEvangelCost", can_pay, pay),
    Handler::effect("EmrakulsEvangel.EmrakulsEvangelEffect", apply)
        .tokens(&["EldraziHorrorToken"]),
];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let o = game.obj(cx.source);
    o.zone == Zone::Battlefield && o.controller == cx.seat
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let o = game.obj(cx.source);
    if o.zone != Zone::Battlefield || o.controller != cx.seat {
        return Some(false);
    }
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != cx.source
                && game.obj(id).controller == cx.seat
                && game.has_type(id, CardType::Creature)
                && !game.has_subtype(id, "Eldrazi")
        })
        .collect();
    sacrifice(game, cx.source);
    let mut count: i32 = 1;
    if !others.is_empty() {
        let chosen = choose_cards(
            game,
            d,
            cx.seat,
            &others,
            &others,
            0,
            others.len(),
            "other non-Eldrazi creatures to sacrifice",
        )?;
        for id in chosen {
            if game.obj(id).zone == Zone::Battlefield {
                sacrifice(game, id);
                count += 1;
            }
        }
    }
    game.watch.card_watch.push(("emrakuls_evangel".to_string(), cx.source, count));
    Some(true)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let count = game
        .watch
        .card_watch
        .iter()
        .rposition(|(k, id, _)| k == "emrakuls_evangel" && *id == cx.source_id())
        .map(|i| game.watch.card_watch.remove(i).2)
        .unwrap_or(0);
    if count > 0 {
        cx.create_tokens(game, d, token, count);
    }
    Some(())
}
