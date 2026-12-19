//! Custody Battle: "Enchanted creature has 'At the beginning of your upkeep, target opponent gains control of this
//! creature unless you sacrifice a land.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CustodyBattle.CustodyBattleUnlessPaysEffect", apply)];

/// Offers the controller the choice to sacrifice a land; if they do not, gives permanent control of the source
/// creature to the targeted opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Land)
        })
        .collect();
    if !lands.is_empty() && choose_use(game, d, you, "Sacrifice a land?")? {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards_with(game, d, you, &lands, &lands, 1, 1, &rule, true)?;
        if let Some(&land) = chosen.first() {
            sacrifice(game, land);
            if game.obj(land).zone != Zone::Battlefield {
                return Some(());
            }
        }
    }
    if cx.source_on_battlefield(game) {
        if let Some(opp) = cx.player(0) {
            let o = cx.source_id();
            let before = game.obj(o).controller;
            let zcc = game.obj(o).zcc;
            game.control_changes.push(crate::state::ControlChange {
                target: o,
                zcc,
                to: opp,
                before,
                until: crate::state::ControlUntil::Forever,
            });
            if before != opp {
                set_controller(game, o, opp);
            }
            refresh_control(game);
            if log::kept(game) {
                let line = format!("{} gains control of {}", log::player(opp), log::object(game, o));
                log::inform(game, line);
            }
        }
    }
    Some(())
}
