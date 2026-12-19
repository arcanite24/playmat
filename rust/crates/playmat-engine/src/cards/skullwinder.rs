//! Skullwinder: "Deathtouch. When Skullwinder enters, return target card from your graveyard to your hand, then
//! choose an opponent. That player returns a card from their graveyard to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Skullwinder.SkullwinderEffect", apply)];

/// Controller chooses an opponent (non-targeting), then that opponent returns a card from their graveyard to their
/// hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = (0..game.seats()).filter(|&s| s != you && !game.player(s).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
    let opp = loop {
        match ask(game, d, you, &q) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let line = format!(
        "{}: {} has chosen {}",
        log::object(game, cx.source_id()),
        log::player(you),
        log::player(opp)
    );
    log::inform(game, line);
    let gy: Vec<ObjId> = game.player(opp).graveyard.to_vec();
    if !gy.is_empty() {
        let picked = choose_cards(game, d, opp, &gy, &gy, 1, 1, "a card from your graveyard to return to your hand")?;
        if let Some(&card) = picked.first() {
            if game.obj(card).zone == Zone::Graveyard {
                game.move_to(card, Zone::Hand);
            }
        }
    }
    Some(())
}
