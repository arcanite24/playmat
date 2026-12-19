//! Karona, False God: "Haste. At the beginning of each player's upkeep, that player untaps Karona, False God and
//! gains control of it. Whenever Karona attacks, creatures of the creature type of your choice get +3/+3 until end
//! of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KaronaFalseGod.KaronaFalseGodUntapGetControlEffect", untap_and_gain_control),
    Handler::effect("KaronaFalseGod.KaronaFalseGodEffect", boost_chosen_type),
];

/// Untaps Karona and gives control of it to the player whose upkeep began, replacing any previous control effect on
/// Karona for that same player.
fn untap_and_gain_control(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(new_ctrl) = cx.player(0).or(game.active) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, zcc) = cx.source;
    untap_permanent(game, src);
    if log::kept(game) {
        let line = format!("{} untaps {}", log::player(new_ctrl), log::object(game, src));
        log::inform(game, line);
    }
    let before = game.obj(src).controller;
    game.control_changes.retain(|c| !(c.target == src && c.zcc == zcc && c.to == new_ctrl));
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: new_ctrl,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != new_ctrl {
        set_controller(game, src, new_ctrl);
    }
    Some(())
}

/// Chooses a creature type and gives all creatures of that type +3/+3 until end of turn.
fn boost_chosen_type(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!("{} has chosen {chosen}", log::player(you));
        log::inform(game, line);
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.has_subtype(o, &chosen))
        .collect();
    for o in creatures {
        boost(game, o, 3, 3, Duration::EndOfTurn);
    }
    Some(())
}
