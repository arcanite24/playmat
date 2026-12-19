//! Stitcher Geralf: "{2}{U}, {T}: Each player mills three cards. Exile up to two creature cards put into graveyards
//! this way. Create an X/X blue Zombie creature token, where X is the total power of the cards exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StitcherGeralf.StitcherGeralfEffect", apply)
    .tokens(&["StitcherGeralfZombieToken"])];

/// Each player in turn order starting from the controller mills three cards; the controller may exile up to two
/// creature cards put into graveyards this way, then creates an X/X blue Zombie token with X equal to their total
/// power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let mut milled: Vec<ObjId> = Vec::new();
    for k in 0..n {
        let p = (you + k) % n;
        if game.player(p).lost {
            continue;
        }
        let top: Vec<ObjId> = game.player(p).library.iter().take(3).copied().collect();
        note(game, EventKind::Milled, Some(p), None, None, top.len() as i32);
        for c in &top {
            game.move_to(*c, Zone::Graveyard);
        }
        for c in top {
            if game.obj(c).zone == Zone::Graveyard {
                milled.push(c);
            }
        }
    }
    let creatures: Vec<ObjId> =
        milled.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let chosen = if !milled.is_empty() {
        let rule = item_rule(game, cx.item);
        choose_cards(game, d, you, &milled, &creatures, 0, 2, &rule)?
    } else {
        Vec::new()
    };
    let mut total_power = 0;
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            total_power += game.obj(c).def.power;
            game.move_to(c, Zone::Exile);
        }
    }
    let mut token = cx.tokens[0].clone();
    token.power = total_power;
    token.toughness = total_power;
    cx.create_tokens(game, d, &token, 1);
    Some(())
}
