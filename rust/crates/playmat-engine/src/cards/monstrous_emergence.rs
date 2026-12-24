//! Monstrous Emergence: "As an additional cost to cast this spell, choose a creature you control or reveal a creature
//! card from your hand. Monstrous Emergence deals damage equal to the power of the creature you chose or the card
//! you revealed to target creature."

use super::*;

const MARK: &str = "monstrous_emergence:";

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("MonstrousEmergence.MonstrousEmergenceCost", can_pay, pay),
    Handler::value("MonstrousEmergence.MonstrousEmergenceValue", chosen_or_revealed_power),
];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let has_bf = game
        .battlefield
        .iter()
        .any(|&p| !game.obj(p).phased_out && game.obj(p).controller == cx.seat && game.has_type(p, CardType::Creature));
    let has_hand = game.player(cx.seat).hand.iter().any(|&c| game.obj(c).is(CardType::Creature));
    has_bf || has_hand
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == cx.seat && game.has_type(p, CardType::Creature))
        .collect();
    let hand = game.player(cx.seat).hand.clone();
    let hand_creatures: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature))
        .collect();
    let use_permanent = match (!creatures.is_empty(), !hand_creatures.is_empty()) {
        (true, true) => choose_use(
            game,
            d,
            cx.seat,
            "Choose a creature you control? (No = reveal a creature card from your hand)",
        )?,
        (true, false) => true,
        (false, true) => false,
        (false, false) => return Some(false),
    };
    let power = if use_permanent {
        let chosen = choose_cards(game, d, cx.seat, &creatures, &creatures, 1, 1, "creature you control")?;
        let Some(&perm) = chosen.first() else {
            return Some(false);
        };
        game.power_toughness(perm).0
    } else {
        let chosen = choose_cards(
            game,
            d,
            cx.seat,
            &hand,
            &hand_creatures,
            1,
            1,
            "creature card from your hand to reveal",
        )?;
        let Some(&card) = chosen.first() else {
            return Some(false);
        };
        let zcc = game.obj(cx.source).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Hand)],
        });
        game.obj(card).def.power
    };
    let o = game.obj_mut(cx.source);
    o.marks.retain(|m| !m.starts_with(MARK));
    o.marks.push(format!("{MARK}{power}"));
    Some(true)
}

fn chosen_or_revealed_power(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    game.obj(source)
        .marks
        .iter()
        .find_map(|m| m.strip_prefix(MARK)?.parse::<i32>().ok())
        .unwrap_or(0)
}
