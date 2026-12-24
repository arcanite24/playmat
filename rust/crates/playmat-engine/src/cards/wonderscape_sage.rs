//! Wonderscape Sage: "Flying. {T}, Return a land you control to its owner's hand: Draw a card. Then discard a card
//! unless that land had a nonbasic land type."

use super::*;

const NONBASIC_KEY: &str = "WonderscapeSage.nonbasic";

const NONBASIC_LAND_TYPES: &[&str] = &[
    "Cave",
    "Desert",
    "Dimension",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Reef",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("WonderscapeSage.WonderscapeSageReturnCost", can_pay, pay),
    Handler::effect("WonderscapeSage.WonderscapeSageEffect", apply),
];

fn lands_controlled(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == seat && game.has_type(id, CardType::Land))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !lands_controlled(game, cx.seat).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let lands = lands_controlled(game, cx.seat);
    if lands.is_empty() {
        return Some(false);
    }
    let chosen = pick_objects(game, d, cx.seat, &lands, 1, 1)?;
    let Some(&land) = chosen.first() else {
        return Some(false);
    };
    if game.obj(land).zone != Zone::Battlefield {
        return Some(false);
    }
    let nonbasic = NONBASIC_LAND_TYPES.iter().any(|t| game.has_subtype(land, t));
    game.move_to(land, Zone::Hand);
    game.watch.card_watch.retain(|(k, o, _)| !(k == NONBASIC_KEY && *o == cx.source));
    if nonbasic {
        game.watch.card_watch.push((NONBASIC_KEY.to_string(), cx.source, 1));
    }
    Some(true)
}

/// Draws a card, then discards a card unless the land returned as the cost had a nonbasic land type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let had_nonbasic = game
        .watch
        .card_watch
        .iter()
        .position(|(k, o, _)| k == NONBASIC_KEY && *o == src)
        .map(|i| game.watch.card_watch.remove(i).2 > 0)
        .unwrap_or(false);
    draw(game, you, 1);
    if !had_nonbasic {
        discard(game, d, you, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
