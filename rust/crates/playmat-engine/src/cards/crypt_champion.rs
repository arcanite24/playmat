//! Crypt Champion: "When Crypt Champion enters the battlefield, each player puts a creature card with mana value 3
//! or less from their graveyard onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CryptChampion.CryptChampionEffect", apply)];

/// Each player in turn order starting from the controller chooses a creature card with mana value 3 or less in their
/// graveyard, then all chosen cards enter the battlefield simultaneously under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut to_enter: Vec<(ObjId, Seat)> = Vec::new();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let possible: Vec<ObjId> = game
            .player(p)
            .graveyard
            .iter()
            .copied()
            .filter(|c| {
                let o = game.obj(*c);
                o.owner == p && o.def.is(CardType::Creature) && o.def.mana_value() <= 3
            })
            .collect();
        if possible.is_empty() {
            continue;
        }
        let chosen = choose_cards(
            game,
            d,
            p,
            &possible,
            &possible,
            1,
            1,
            "creature card with mana value 3 or less from your graveyard",
        )?;
        if let Some(&c) = chosen.first() {
            to_enter.push((c, p));
        }
    }
    if to_enter.is_empty() {
        return Some(());
    }
    let cards: Vec<ObjId> = to_enter.iter().map(|(c, _)| *c).collect();
    game.entering_together = cards.clone();
    let pending_before = game.pending.len();
    for (c, p) in to_enter {
        if game.obj(c).zone == Zone::Graveyard {
            enter_battlefield(game, d, c, p, false);
        }
    }
    game.entering_together.clear();
    if game.pending.len() > pending_before + 1 {
        let mut fired = game.pending.split_off(pending_before);
        let key = |g: &Game, t: &StackItem| {
            let event = t.entering.unwrap_or(t.card);
            let at = cards.iter().position(|c| *c == event).unwrap_or(cards.len());
            (at, g.trigger_key(t))
        };
        fired.sort_by_key(|t| key(game, t));
        game.pending.extend(fired);
    }
    (!d.stopped()).then_some(())
}
