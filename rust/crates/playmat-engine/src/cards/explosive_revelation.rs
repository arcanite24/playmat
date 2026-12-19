//! Explosive Revelation: "Choose any target. Reveal cards from the top of your library until you reveal a nonland
//! card. Explosive Revelation deals damage equal to that card's mana value to that permanent or player. Put the
//! nonland card into your hand and the rest on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExplosiveRevelation.ExplosiveRevelationEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let library = game.player(controller).library.clone();
    if library.is_empty() {
        return Some(());
    }
    let mut revealed = Vec::new();
    let mut nonland = None;
    for card in library {
        revealed.push(card);
        if !game.obj(card).def.is(CardType::Land) {
            nonland = Some(card);
            break;
        }
    }
    if log::kept(game) {
        let names: Vec<String> = revealed.iter().map(|&c| log::object(game, c)).collect();
        log::inform(game, format!("{} reveals {}", log::player(controller), names.join(", ")));
    }
    let damage = nonland.map(|c| game.obj(c).def.mana_value() as i32).unwrap_or(0);
    for target in cx.legal.first().cloned().unwrap_or_default() {
        match target {
            Target::Obj(o) if game.obj(o).zone == Zone::Battlefield => {
                deal_damage(game, cx.source_id(), Target::Obj(o), damage, false);
            }
            Target::Player(p) => {
                deal_damage(game, cx.source_id(), Target::Player(p), damage, false);
            }
            _ => {}
        }
    }
    if let Some(card) = nonland {
        game.move_to(card, Zone::Hand);
        revealed.retain(|&c| c != card);
    }
    if !put_on_library(game, d, controller, &revealed, false, true) {
        return None;
    }
    Some(())
}
