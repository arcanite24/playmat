//! Gilt-Leaf Ambush: "Create two 1/1 green Elf Warrior creature tokens. Clash with an opponent. If you win, those
//! creatures gain deathtouch until end of turn."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GiltLeafAmbush.GiltLeafAmbushCreateTokenEffect", apply).tokens(&["ElfWarriorToken"]),
];

/// Creates two Elf Warrior tokens, clashes with an opponent, and grants those tokens deathtouch until end of turn if won.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before = game.objs.len();
    cx.create_tokens(game, d, &cx.tokens[0], 2);
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    let (won, _) = do_clash(game, d, cx.controller(), cx.source)?;
    if won {
        for (t, zcc) in made {
            if game.obj(t).zone == Zone::Battlefield && game.obj(t).zcc == zcc {
                Arc::make_mut(&mut game.grants).push(Grant {
                    target: t,
                    zcc,
                    ability: AbilityDef::DeathtouchAbility,
                    until_end_of_turn: true,
                    until_turn_of: None,
                });
            }
        }
    }
    Some(())
}
