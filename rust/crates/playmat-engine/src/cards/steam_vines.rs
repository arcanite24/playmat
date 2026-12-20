//! Steam Vines: "Enchant land. When enchanted land becomes tapped, destroy it and Steam Vines deals 1 damage to that
//! land's controller. That player attaches Steam Vines to a land of their choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SteamVines.SteamVinesEffect", apply)];

/// Destroys the enchanted land (if still on the battlefield), deals 1 damage to its controller, and has that player
/// attach Steam Vines to a land of their choice.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let attached = game.obj(src).attached_to.or(game.obj(src).lki_attached_to);
    let Some((land, land_zcc)) = attached else { return Some(()) };
    let lands_controller = game.obj(land).controller;
    if game.obj(land).zone == Zone::Battlefield && game.obj(land).zcc == land_zcc && !game.obj(land).phased_out {
        destroy_with(game, land, true);
        deal_damage(game, src, Target::Player(lands_controller), 1, false);
    }
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, lands_controller, &lands, &lands, 1, 1, "land")?;
    let Some(&chosen) = picked.first() else { return Some(()) };
    if game.obj(chosen).zone == Zone::Battlefield
        && !game.obj(chosen).phased_out
        && game.has_type(chosen, CardType::Land)
        && cx.source_on_battlefield(game)
    {
        if log::kept(game) {
            let line = format!(
                "{} attaches {} to {}",
                log::player(lands_controller),
                log::object(game, src),
                log::object(game, chosen)
            );
            log::inform(game, line);
        }
        let chosen_zcc = game.obj(chosen).zcc;
        game.attach_to(src, chosen, chosen_zcc);
    }
    Some(())
}
