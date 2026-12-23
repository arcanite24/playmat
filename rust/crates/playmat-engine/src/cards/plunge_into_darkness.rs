//! Plunge into Darkness: "Sacrifice any number of creatures, then you gain 3 life for each sacrificed creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PlungeIntoDarkness.PlungeIntoDarknessLifeEffect", apply),
    Handler::effect("PlungeIntoDarkness.PlungeIntoDarknessSearchEffect", pay_life_and_look),
];

/// Pay X life, then look at the top X cards of your library, put one into your hand, and exile the rest.
fn pay_life_and_look(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max_life = game.player(you).life.max(0);
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: max_life }) {
            Answer::Int(n) if (0..=max_life).contains(&n) => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if x > 0 {
        lose_life(game, you, x);
    }
    let mut top: Vec<ObjId> = game.player(you).library.iter().take(x as usize).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &top, &top, 1, 1, "card to put into your hand")?;
    if let Some(&card) = chosen.first() {
        top.retain(|&c| c != card);
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Hand);
        }
    }
    for card in top {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}

/// Lets you sacrifice any number of creatures, then gains 3 life for each creature actually sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == controller && game.has_type(*id, CardType::Creature))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &creatures, &creatures, 0, usize::MAX, &rule)?;
    let mut num_sacrificed = 0i32;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield && game.obj(id).controller == controller {
            let before_zcc = game.obj(id).zcc;
            sacrifice(game, id);
            if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != before_zcc {
                num_sacrificed += 1;
            }
        }
    }
    if num_sacrificed > 0 {
        gain_life(game, controller, 3 * num_sacrificed);
    }
    Some(())
}
