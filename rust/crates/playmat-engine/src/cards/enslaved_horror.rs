//! Enslaved Horror: "When Enslaved Horror enters, each other player may return a creature card from their graveyard
//! to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EnslavedHorror.EnslavedHorrorEffect", apply)];

/// Each other living player in turn order may choose a creature card in their graveyard (not targeted); all chosen
/// cards then enter the battlefield simultaneously under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut to_battlefield: Vec<ObjId> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if p == you || game.player(p).lost {
            continue;
        }
        let graveyard = game.player(p).graveyard.clone();
        let possible: Vec<ObjId> =
            graveyard.iter().copied().filter(|&c| game.obj(c).is(CardType::Creature)).collect();
        if possible.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &graveyard, &possible, 0, 1, "put onto the battlefield")?;
        if let Some(&card) = chosen.first() {
            to_battlefield.push(card);
        }
    }
    if !to_battlefield.is_empty() {
        game.entering_together = to_battlefield.clone();
        let pending_before = game.pending.len();
        for &c in &to_battlefield {
            let owner = game.obj(c).owner;
            enter_battlefield(game, d, c, owner, false);
        }
        game.entering_together.clear();
        if game.pending.len() > pending_before + 1 {
            let mut fired = game.pending.split_off(pending_before);
            let key = |g: &Game, t: &StackItem| {
                let event = t.entering.unwrap_or(t.card);
                let at = to_battlefield.iter().position(|c| *c == event).unwrap_or(to_battlefield.len());
                (at, g.trigger_key(t))
            };
            fired.sort_by_key(|t| key(game, t));
            game.pending.extend(fired);
        }
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
