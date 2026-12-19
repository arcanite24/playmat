//! Road of Return: "Choose one: Return target permanent card from your graveyard to your hand; or put your commander
//! into your hand from the command zone. Entwine {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RoadOfReturn.RoadOfReturnEffect", apply)];

/// Moves your commander from the command zone to your hand; with two commanders there, asks which one.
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
        let pick_first = ask_choice_bool(
            game,
            d,
            you,
            "Return which commander to hand?".into(),
            first_name,
            second_name,
        )?;
        let chosen = if pick_first { commanders[0] } else { commanders[1] };
        game.move_to(chosen, Zone::Hand);
    }
    Some(())
}
