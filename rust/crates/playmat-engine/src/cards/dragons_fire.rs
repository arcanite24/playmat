//! Dragon's Fire:
//! "As an additional cost to cast this spell, you may reveal a Dragon card from your hand or choose a Dragon you
//! control.
//! Dragon's Fire deals 3 damage to target creature or planeswalker. If you revealed a Dragon card or chose a Dragon
//! as you cast this spell, Dragon's Fire deals damage equal to the power of that card or creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("DragonsFire.DragonsFireCost", can_pay, pay),
    Handler::effect("DragonsFire.DragonsFireEffect", apply),
];

const WATCH_KEY: &str = "dragons_fire_dmg";

fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let you = cx.seat;
    let src = cx.source;
    game.watch.card_watch.retain(|(k, id, _)| !(k == WATCH_KEY && *id == src));

    let hand_dragons: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&id| id != src && game.has_subtype(id, "Dragon"))
        .collect();
    let bf_dragons: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_subtype(id, "Dragon"))
        .collect();

    if !hand_dragons.is_empty()
        && choose_use(game, d, you, "Reveal a Dragon card from your hand?")?
    {
        let chosen = choose_cards(game, d, you, &hand_dragons, &hand_dragons, 1, 1, "Dragon card to reveal")?;
        if let Some(&card) = chosen.first() {
            let zcc = game.obj(src).zcc;
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc,
                paren: false,
                cards: vec![(card, Zone::Hand)],
            });
            let power = game.obj(card).def.power;
            game.watch.card_watch.push((WATCH_KEY.to_string(), src, power));
            return Some(true);
        }
    }

    if !bf_dragons.is_empty()
        && choose_use(game, d, you, "Choose a Dragon you control?")?
    {
        let chosen = choose_cards(game, d, you, &bf_dragons, &bf_dragons, 1, 1, "Dragon you control")?;
        if let Some(&dragon) = chosen.first() {
            let power = game.power_toughness(dragon).0;
            game.watch.card_watch.push((WATCH_KEY.to_string(), src, power));
            return Some(true);
        }
    }

    Some(true)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let src = cx.source_id();
    let dmg = game
        .watch
        .card_watch
        .iter()
        .rev()
        .find(|(k, id, _)| k == WATCH_KEY && *id == src)
        .map_or(3, |(_, _, n)| *n);
    game.watch.card_watch.retain(|(k, id, _)| !(k == WATCH_KEY && *id == src));
    if dmg > 0 {
        deal_damage(game, src, Target::Obj(target), dmg, false);
    }
    Some(())
}
