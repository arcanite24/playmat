//! Glacian, Powerstone Engineer: "{T}, Tap X untapped artifacts you control: Look at the top X cards of your library.
//! Put one of those cards into your hand and the rest into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GlacianPowerstoneEngineer.GlacianPowerstoneEngineerEffect", apply),
    Handler::pay_cost("GlacianPowerstoneEngineer.GlacianPowerstoneEngineerCost", can_pay, pay),
];

fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let available: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == cx.seat && game.has_type(id, CardType::Artifact) && !game.obj(id).tapped
        })
        .collect();
    let max = available.len() as i32;
    let x = if max <= 0 {
        0
    } else {
        loop {
            match ask(game, d, cx.seat, &Query::Amount { min: 0, max }) {
                Answer::Int(n) if (0..=max).contains(&n) => break n,
                Answer::Bool(false) => return Some(false),
                Answer::Stop => return None,
                _ => {}
            }
        }
    };
    if let Some(item) = Arc::make_mut(&mut game.stack).last_mut() {
        item.x = x;
    }
    if x == 0 {
        return Some(true);
    }
    let chosen = choose_cards_with(
        game,
        d,
        cx.seat,
        &available,
        &available,
        x as usize,
        x as usize,
        "untapped artifacts you control",
        true,
    )?;
    if chosen.len() != x as usize {
        return Some(false);
    }
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield && !game.obj(id).tapped {
            tap(game, id);
        }
    }
    Some(true)
}

/// Looks at the top X cards of your library, puts one into your hand, and puts the rest into your graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    if x < 1 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &cards, &cards, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        game.move_to(card, Zone::Hand);
    }
    for c in cards {
        if !chosen.contains(&c) && game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
