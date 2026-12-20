//! Curse of Bounty: "Whenever enchanted player is attacked, untap all nonland permanents you control. Each opponent
//! attacking that player untaps all nonland permanents they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CurseOfBounty.CurseOfBountyEffect", apply)];

/// Untaps all nonland permanents controlled by Curse of Bounty's controller and each opponent attacking the enchanted
/// player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(enchanted_player) = game.attached_player(src).or(game.obj(src).lki_attached_to_player) else {
        return Some(());
    };
    let mut players: Vec<Seat> = vec![you];
    for &attacker in game.battlefield.iter() {
        let o = game.obj(attacker);
        if o.attacking == Some(enchanted_player) && o.attacking_pw.is_none() && o.controller != you {
            let atk_ctrl = o.controller;
            if !players.contains(&atk_ctrl) {
                players.push(atk_ctrl);
            }
        }
    }
    let to_untap: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && players.contains(&o.controller) && !game.has_type(id, CardType::Land)
        })
        .collect();
    for id in to_untap {
        untap_permanent(game, id);
    }
    Some(())
}
