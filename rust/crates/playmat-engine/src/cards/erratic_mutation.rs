//! Erratic Mutation: "Choose target creature. Reveal cards from the top of your library until you reveal a nonland
//! card. That creature gets +X/-X until end of turn, where X is that card's mana value. Put all cards revealed this
//! way on the bottom of your library in any order."

use super::*;
use crate::card::{Amount, Duration};

pub const HANDLERS: &[Handler] = &[Handler::effect("ErraticMutation.ErraticMutationEffect", apply)];

/// Reveals from the top of the library until a nonland card, gives the target +X/-X, then bottoms revealed cards in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut nonland: Option<ObjId> = None;
    for c in game.player(you).library.iter().copied() {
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
        if let Some(target) = cx.obj(0) {
            if game.obj(target).zone == Zone::Battlefield {
                let e = EffectDef::BoostTargetEffect {
                    power: Amount::Fixed(mv),
                    toughness: Amount::Fixed(-mv),
                    duration: Duration::EndOfTurn,
                };
                cx.run_on(game, d, &[e], vec![Target::Obj(target)]);
            }
        }
    }
    put_on_library(game, d, you, &revealed, false, true).then_some(())
}
