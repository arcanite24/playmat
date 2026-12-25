//! Tempting Wurm: "When Tempting Wurm enters, each opponent may put any number of artifact, creature, enchantment,
//! and/or land cards from their hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemptingWurm.TemptingWurmEffect", apply)];

/// Each living opponent chooses any number of artifact, creature, enchantment, and/or land cards from their hand;
/// all chosen cards enter the battlefield together under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = game.opponents_of(you).into_iter().filter(|&p| !game.player(p).lost).collect();
    let mut chosen_all: Vec<ObjId> = Vec::new();
    for opp in opps {
        // Java uses `new TargetCard(0, Integer.MAX_VALUE, Zone.HAND, filter)` with `target.chooseTarget(...)`,
        // which collects matching cards from all living players' hands in turn order and prompts in rounds.
        let n = game.seats();
        let matching: Vec<ObjId> = (0..n)
            .map(|i| (opp + i) % n)
            .filter(|&p| !game.player(p).lost)
            .flat_map(|p| game.player(p).hand.iter().copied())
            .filter(|&c| {
                game.has_type(c, CardType::Artifact)
                    || game.has_type(c, CardType::Creature)
                    || game.has_type(c, CardType::Enchantment)
                    || game.has_type(c, CardType::Land)
            })
            .collect();
        if matching.is_empty() {
            continue;
        }
        let picked = choose_cards_rounds(game, d, opp, &matching, 0, usize::MAX)?;
        for c in picked {
            if !chosen_all.contains(&c) {
                chosen_all.push(c);
            }
        }
    }
    if chosen_all.is_empty() {
        return Some(());
    }
    game.entering_together = chosen_all.clone();
    let pending_before = game.pending.len();
    for &c in &chosen_all {
        if game.obj(c).zone == Zone::Hand {
            let owner = game.obj(c).owner;
            enter_battlefield(game, d, c, owner, false);
        }
    }
    game.entering_together.clear();
    if game.pending.len() > pending_before + 1 {
        let mut fired = game.pending.split_off(pending_before);
        let key = |g: &Game, t: &StackItem| {
            let event = t.entering.unwrap_or(t.card);
            let at = chosen_all.iter().position(|c| *c == event).unwrap_or(chosen_all.len());
            (at, g.trigger_key(t))
        };
        fired.sort_by_key(|t| key(game, t));
        game.pending.extend(fired);
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
