//! Netherborn Altar: "{T}, Put a soul counter on Netherborn Altar: Put your commander into your hand from the command
//! zone. Then you lose 3 life for each soul counter on Netherborn Altar."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NetherbornAltar.NetherbornAltarEffect", apply)];

/// Moves your commander from the command zone to your hand (asking which if two are there), then causes you to lose 3
/// life for each soul counter on this artifact (using LKI counters if it left the battlefield).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let commanders: Vec<ObjId> = game
        .command
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.is_commander && o.owner == you && game.player(you).commanders.contains(&id)
        })
        .collect();
    if commanders.len() == 1 {
        game.move_to(commanders[0], Zone::Hand);
    } else if commanders.len() == 2 {
        let first_name = game.obj(commanders[0]).name().to_string();
        let second_name = game.obj(commanders[1]).name().to_string();
        let pick_first =
            ask_choice_bool(game, d, you, "Return which commander to hand?".into(), first_name, second_name)?;
        let chosen = if pick_first { commanders[0] } else { commanders[1] };
        game.move_to(chosen, Zone::Hand);
    }
    let src = cx.source_id();
    let obj = game.obj(src);
    let count = if obj.zone == Zone::Battlefield && obj.zcc == cx.source.1 {
        obj.counter("soul")
    } else {
        obj.lki_counters.iter().filter(|(n, _)| n == "soul").map(|(_, k)| *k).sum()
    };
    if count > 0 {
        lose_life_by(game, you, 3 * count, Some(src), false);
    }
    Some(())
}
