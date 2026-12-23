//! Manor Guardian: "When Manor Guardian dies, each player seeks a nonland card with mana value 2 or less."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManorGuardian.ManorGuardianEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let matches: Vec<ObjId> = game
            .player(p)
            .library
            .iter()
            .copied()
            .filter(|&id| {
                let def = &game.obj(id).def;
                !def.is(CardType::Land) && def.mana_value() <= 2
            })
            .collect();
        if matches.is_empty() {
            continue;
        }
        let idx = game.rng.next_int_bound(matches.len() as i32) as usize;
        let card = matches[idx];
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
