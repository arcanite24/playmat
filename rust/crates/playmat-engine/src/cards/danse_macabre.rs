//! Danse Macabre: "Each player sacrifices a nontoken creature. Roll a d20 and add the toughness of the creature you
//! sacrificed this way. 1-14 | Return a creature card put into a graveyard this way to the battlefield under your
//! control. 15+ | Return up to two creature cards put into graveyards this way to the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DanseMacabre.DanseMacabreEffect", apply)];

/// Has each player sacrifice a nontoken creature, rolls a d20 plus the toughness of the creature the controller
/// sacrificed, and returns one (on 1-14) or up to two (on 15+) of those creature cards from graveyards to the
/// battlefield under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let order: Vec<Seat> =
        (0..game.seats()).map(|i| (you + i) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    let mut toughness = 0;
    let mut sacrificed: Vec<ObjId> = Vec::new();
    for player in order {
        let pool: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                !o.phased_out && o.controller == player && !o.token && game.has_type(id, CardType::Creature)
            })
            .collect();
        if pool.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, player, &pool, &pool, 1, 1, &rule)?;
        let Some(&perm) = chosen.first() else { continue };
        if player == you {
            toughness += game.power_toughness(perm).1;
        }
        sacrificed.push(perm);
        sacrifice(game, perm);
    }
    let result = roll_die(game, you, 20, cx.source_id()) + toughness;
    let cards: Vec<ObjId> = sacrificed
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Graveyard && game.obj(c).def.is(CardType::Creature))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let (min, max) = if result >= 15 {
        (0, 2)
    } else if result > 0 {
        (1, 1)
    } else {
        return Some(());
    };
    let chosen = choose_cards(game, d, you, &cards, &cards, min, max, &rule)?;
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
