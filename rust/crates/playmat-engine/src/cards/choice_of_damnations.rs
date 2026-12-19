//! Choice of Damnations: "Target opponent chooses a number. You may have that player lose that much life. If you
//! don't, that player sacrifices all but that many permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChoiceOfDamnations.ChoiceOfDamnationsEffect", apply)];

/// Target opponent chooses a non-negative integer; the controller chooses whether that player loses that much life
/// or sacrifices all but that many permanents they control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let num_permanents = game.battlefield.iter().filter(|&&p| game.obj(p).controller == target_player).count() as i32;
    let amount = loop {
        match ask(game, d, target_player, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let message = format!("Shall {} lose {} life?", log::player(target_player), amount);
    if choose_use(game, d, you, &message)? {
        lose_life(game, target_player, amount);
    } else if num_permanents > amount {
        let to_sac = (num_permanents - amount) as usize;
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == target_player)
            .collect();
        let rule = if to_sac == 1 { "permanent to sacrifice" } else { "permanents to sacrifice" };
        let chosen = choose_cards(game, d, target_player, &perms, &perms, to_sac, to_sac, rule)?;
        for p in chosen {
            if game.obj(p).zone == Zone::Battlefield {
                sacrifice(game, p);
            }
        }
    }
    Some(())
}
