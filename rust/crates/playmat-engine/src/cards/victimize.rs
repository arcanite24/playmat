//! Victimize: "Choose two target creature cards in your graveyard. Sacrifice a creature. If you do, return the chosen
//! cards to the battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Victimize.VictimizeEffect", apply)];

/// Prompts the controller to sacrifice a creature; if they do, returns the targeted creature cards from their graveyard
/// to the battlefield tapped.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Creature)
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?;
    let Some(&perm) = chosen.first() else {
        return Some(());
    };
    let zcc = game.obj(perm).zcc;
    sacrifice(game, perm);
    let sacrificed = game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc;
    if !sacrificed {
        return Some(());
    }
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if !cards.is_empty() {
        put_cards(game, d, you, &cards, crate::card::PutCards::BattlefieldTapped);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
