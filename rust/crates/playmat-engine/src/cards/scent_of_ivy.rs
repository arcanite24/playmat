//! Scent of Ivy: "Reveal any number of green cards in your hand. Target creature gets +X/+X until end of turn, where
//! X is the number of cards revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScentOfIvy.ScentOfIvyEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let green_cards: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.colors(c).contains(&Color::G))
        .collect();
    let revealed = if green_cards.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, you, &green_cards, 0, usize::MAX)?
    };
    if !revealed.is_empty() {
        let names: Vec<String> = revealed.iter().map(|&c| log::object(game, c)).collect();
        log::inform(game, format!("{} reveals {}", log::player(you), names.join(", ")));
    }
    let x = revealed.len() as i32;
    if let Some(target) = cx.obj(0) {
        boost(game, target, x, x, Duration::EndOfTurn);
    }
    Some(())
}
