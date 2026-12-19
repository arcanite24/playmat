//! Erratic Explosion: "Choose any target. Reveal cards from the top of your library until you reveal a nonland card.
//! Erratic Explosion deals damage equal to that card's mana value to that permanent or player. Put the revealed cards on
//! the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ErraticExplosion.ErraticExplosionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut nonland: Option<ObjId> = None;
    for c in game.player(controller).library.iter().copied() {
        revealed.push(c);
        if !game.has_type(c, CardType::Land) {
            nonland = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: revealed.iter().map(|c| (*c, Zone::Library)).collect(),
        });
    }
    if let Some(card) = nonland {
        let mv = game.obj(card).def.mana_value() as i32;
        if let Some(target) = cx.target(0) {
            match target {
                Target::Obj(o) if game.obj(o).zone == Zone::Battlefield => {
                    deal_damage(game, cx.source_id(), target, mv, false);
                }
                Target::Player(_) => {
                    deal_damage(game, cx.source_id(), target, mv, false);
                }
                _ => {}
            }
        }
    }
    put_on_library(game, d, controller, &revealed, false, true).then_some(())
}
