//! Skull Storm: "Each opponent sacrifices a creature of their choice. Each opponent who can't loses half their life,
//! rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkullStorm.SkullStormEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    for opp in game.opponents_of(you) {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == opp && game.has_type(id, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            let life = game.player(opp).life;
            if life > 0 {
                let to_lose = (life as u32).div_ceil(2) as i32;
                lose_life(game, opp, to_lose);
            }
        } else {
            let chosen = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, &rule)?;
            if let Some(&perm) = chosen.first() {
                sacrifice(game, perm);
            }
        }
    }
    Some(())
}
