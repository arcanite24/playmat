//! Sengir Nosferatu token ability: "{1}{B}, Sacrifice this creature: Return an exiled card named Sengir Nosferatu to
//! the battlefield under its owner's control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SengirNosferatu.ReturnSengirNosferatuEffect", apply),
    Handler::effect("SengirNosferatuBatToken.ReturnSengirNosferatuEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).zone == Zone::Exile && game.obj(c).def.name == "Sengir Nosferatu")
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "")?;
    if let Some(&card) = chosen.first() {
        let owner = game.obj(card).owner;
        enter_battlefield(game, d, card, owner, false);
    }
    Some(())
}
