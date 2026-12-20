//! Burning of Xinye: "You destroy four lands you control, then target opponent destroys four lands they control.
//! Then Burning of Xinye deals 4 damage to each creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BurningOfXinye.BurningOfXinyeEffect", apply)];

/// The controller destroys four lands they control, then the target opponent destroys four lands they control. The
/// 4 damage to each creature is a separate effect on the spell.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    player_destroys(game, d, cx.controller())?;
    if let Some(opponent) = cx.player(0) {
        player_destroys(game, d, opponent)?;
    }
    Some(())
}

fn player_destroys(game: &mut Game, d: &mut dyn Decider, player: Seat) -> Option<()> {
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == player && !game.obj(*o).phased_out && game.has_type(*o, CardType::Land))
        .collect();
    let amount = lands.len().min(4);
    if amount == 0 {
        return Some(());
    }
    let chosen = choose_cards_rounds_rule(game, d, player, &lands, amount, amount, "destroy")?;
    for land in chosen {
        if game.obj(land).zone == Zone::Battlefield {
            destroy(game, land);
        }
    }
    Some(())
}
