//! Scent of Brine: "Reveal any number of blue cards in your hand. Counter target spell unless its controller pays
//! {1} for each card revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScentOfBrine.ScentOfBrineEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let blue: Vec<ObjId> = hand.iter().copied().filter(|c| game.colors(*c).contains(&Color::U)).collect();
    let rule = item_rule(game, cx.item);
    let revealed = if !hand.is_empty() {
        choose_cards(game, d, you, &hand, &blue, 0, usize::MAX, &rule)?
    } else {
        Vec::new()
    };
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: revealed.iter().map(|c| (*c, Zone::Hand)).collect(),
        });
        if log::kept(game) {
            let names: Vec<String> = revealed.iter().map(|c| log::object(game, *c)).collect();
            let line = format!("{} revealed {}", log::player(you), names.join(", "));
            log::inform(game, line);
        }
    }
    let eff = EffectDef::CounterUnlessPaysEffect {
        cost: Vec::new(),
        generic: Some(crate::card::Amount::Fixed(revealed.len() as i32)),
        exile: false,
        if_they_do: Vec::new(),
    };
    cx.run(game, d, &[eff]);
    Some(())
}
