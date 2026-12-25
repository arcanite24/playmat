//! Knight-Errant of Eos: "When Knight-Errant of Eos enters, look at the top six cards of your library. You may
//! reveal up to two creature cards with mana value X or less from among them, where X is the number of creatures
//! that convoked Knight-Errant of Eos. Put the revealed cards into your hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KnightErrantOfEos.KnightErrantOfEosEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max_mv = game.obj(cx.source_id()).convoked.len() as i32;
    let top: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    if !top.is_empty() {
        let eligible: Vec<ObjId> = top
            .iter()
            .copied()
            .filter(|&c| {
                let def = &game.obj(c).def;
                def.is(CardType::Creature) && def.mana_value() as i32 <= max_mv
            })
            .collect();
        let chosen = if eligible.is_empty() {
            Vec::new()
        } else {
            choose_cards(
                game,
                d,
                you,
                &top,
                &eligible,
                0,
                2,
                "creature cards with mana value X or less",
            )?
        };
        if !chosen.is_empty() {
            let zcc = game.obj(cx.source_id()).zcc;
            let revealed = chosen.iter().map(|&c| (c, Zone::Library)).collect();
            game.revealed.push(crate::state::Revealed {
                source: cx.source_id(),
                zcc,
                paren: false,
                cards: revealed,
            });
            for c in chosen {
                if game.obj(c).zone == Zone::Library {
                    game.move_to(c, Zone::Hand);
                }
            }
        }
    }
    let mut lib = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
