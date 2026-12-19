//! Wormfang Crab: "When Wormfang Crab enters, an opponent chooses a permanent you control other than Wormfang Crab and
//! exiles it. When Wormfang Crab leaves the battlefield, return the exiled card to the battlefield under its owner's
//! control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WormfangCrab.WormfangCrabExileEffect", apply)];

/// Has the controller choose an opponent (not targeted), then has that opponent choose another permanent the
/// controller controls (not targeted) and exile it linked to Wormfang Crab.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let opps: Vec<Seat> = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = loop {
        match ask(game, d, you, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(
            game,
            format!(
                "{} has selected {} to choose a permanent to exile (source: {})",
                log::player(you),
                log::player(opp),
                log::object(game, src)
            ),
        );
    }
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && o != src)
        .collect();
    if perms.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, opp, &perms, &perms, 1, 1, &rule)?;
    let Some(&perm) = chosen.first() else {
        return Some(());
    };
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile {
        game.obj_mut(perm).exiled_with = Some((src, src_zcc));
        game.exiled_for_source.push((src, src_zcc, perm));
    }
    Some(())
}
