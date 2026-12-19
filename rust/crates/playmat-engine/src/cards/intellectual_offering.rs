//! Intellectual Offering: "Choose an opponent. You and that player each draw three cards. Choose an opponent. Untap
//! all nonland permanents you control and all nonland permanents that player controls."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("IntellectualOffering.IntellectualOfferingDrawEffect", draw_effect),
    Handler::effect("IntellectualOffering.IntellectualOfferingUntapEffect", untap_effect),
];

/// Chooses an opponent (prompting even if there is only one, matching `TargetOpponent(true)`) and returns them.
fn pick_opponent(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<Option<Seat>> {
    let you = cx.controller();
    if game.opponents_of(you).is_empty() {
        return Some(None);
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_target(game, d, you, &TargetDef::TargetOpponent, Some(cx.source_id()), &rule, false)?;
    Some(chosen.first().and_then(|t| if let Target::Player(p) = t { Some(*p) } else { None }))
}

/// Chooses an opponent; you and that player each draw three cards.
fn draw_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opp = pick_opponent(game, d, cx)?;
    draw(game, you, 3);
    if let Some(opp) = opp {
        draw(game, opp, 3);
    }
    Some(())
}

/// Chooses an opponent; untaps all nonland permanents you control and all nonland permanents that player controls.
fn untap_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opp = pick_opponent(game, d, cx)?;
    let own_nonlands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == you && !game.has_type(id, CardType::Land))
        .collect();
    for id in own_nonlands {
        untap_permanent(game, id);
    }
    if let Some(opp) = opp {
        let opp_nonlands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                !game.obj(id).phased_out && game.obj(id).controller == opp && !game.has_type(id, CardType::Land)
            })
            .collect();
        for id in opp_nonlands {
            untap_permanent(game, id);
        }
    }
    Some(())
}
