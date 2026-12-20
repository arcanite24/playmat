//! Disorienting Choice: "For each opponent, choose up to one target artifact or enchantment that player controls.
//! For each permanent chosen this way, its controller may exile it. Then if one or more of the chosen permanents are
//! still on the battlefield, you search your library for up to that many land cards, put them onto the battlefield
//! tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DisorientingChoice.DisorientingChoiceEffect", apply)];

/// asks each targeted permanent's controller whether to exile it, exiles chosen ones simultaneously, then searches lands
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let permanents: Vec<ObjId> = cx
        .legal
        .iter()
        .flat_map(|g| g.iter().filter_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }))
        .collect();
    let mut to_exile = Vec::new();
    let mut lands_to_fetch = 0usize;
    for perm in permanents {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let p_ctrl = game.obj(perm).controller;
        let msg = format!(
            "Exile {}? If you don't, {} will get a land from their library.",
            game.obj(perm).name(),
            log::seat_name(you)
        );
        if choose_use(game, d, p_ctrl, &msg)? {
            if log::kept(game) {
                log::inform(
                    game,
                    format!("{} chose to have their {} exiled.", log::player(p_ctrl), log::object(game, perm)),
                );
            }
            to_exile.push(perm);
        } else {
            if log::kept(game) {
                log::inform(game, format!("{} chose to have {} get a land.", log::player(p_ctrl), log::player(you)));
            }
            lands_to_fetch += 1;
        }
    }
    for perm in to_exile {
        if game.obj(perm).zone == Zone::Battlefield {
            game.move_to(perm, Zone::Exile);
        }
    }
    if lands_to_fetch > 0 {
        let land_filter = Filter::of(vec![Pred::Type { t: CardType::Land }]);
        let chosen = search_library(game, d, you, &land_filter, 0, lands_to_fetch, cx.source_id())?;
        // XMage Java line 112 calls moveCards(card, Zone.BATTLEFIELD, source, game), which enters untapped
        if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    Some(())
}
