//! Druid of Purification: "When Druid of Purification enters the battlefield, starting with you, each player may
//! choose an artifact or enchantment you don't control. Destroy each permanent chosen this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DruidOfPurification.DruidOfPurificationEffect", apply)];

/// starting with controller, each living player may choose an artifact or enchantment not controlled by you; destroys all
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && o.controller != you
                && (game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Enchantment))
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let n = game.seats();
    let order: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&s| !game.player(s).lost).collect();
    let mut to_destroy = Vec::new();
    for seat in order {
        let chosen = choose_cards_rounds(game, d, seat, &possible, 0, 1)?;
        if let Some(&perm) = chosen.first() {
            if !to_destroy.contains(&perm) {
                to_destroy.push(perm);
            }
            if log::kept(game) {
                log::inform(game, format!("{} has chosen {}", log::player(seat), log::object(game, perm)));
            }
        } else if log::kept(game) {
            log::inform(game, format!("{} has not chosen a permanent", log::player(seat)));
        }
    }
    for perm in to_destroy {
        if game.obj(perm).zone == Zone::Battlefield {
            destroy(game, perm);
        }
    }
    Some(())
}
