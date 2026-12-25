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
    // MTG 303.4f/g: an Aura entering the battlefield without being cast can only attach to a permanent already on the
    // battlefield (not one entering simultaneously); if no legal permanent exists, it stays in hand.
    let existing: Vec<ObjId> = game.battlefield.iter().copied().collect();
    let mut aura_targets: Vec<(ObjId, ObjId)> = Vec::new();
    let mut entering: Vec<ObjId> = Vec::with_capacity(chosen_all.len());
    for &c in &chosen_all {
        if game.obj(c).zone != Zone::Hand {
            continue;
        }
        if game.has_subtype(c, "Aura") {
            let owner = game.obj(c).owner;
            let fits: Vec<ObjId> = existing
                .iter()
                .copied()
                .filter(|&p| {
                    game.obj(p).zone == Zone::Battlefield
                        && !game.obj(p).phased_out
                        && !game.protected_from(p, c)
                        && can_attach(game, owner, c, p)
                })
                .collect();
            if fits.is_empty() {
                continue;
            }
            let Some(&to) = choose_cards(game, d, owner, &fits, &fits, 1, 1, "")?.first() else {
                continue;
            };
            aura_targets.push((c, to));
        }
        entering.push(c);
    }
    if entering.is_empty() {
        return Some(());
    }
    game.entering_together = entering.clone();
    let pending_before = game.pending.len();
    for &c in &entering {
        if game.obj(c).zone == Zone::Hand {
            let owner = game.obj(c).owner;
            if let Some(&(_, to)) = aura_targets.iter().find(|&&(a, _)| a == c) {
                if game.obj(to).zone == Zone::Battlefield {
                    let to_zcc = game.obj(to).zcc;
                    game.attach_entering = Some((c, to, to_zcc));
                }
            }
            enter_battlefield(game, d, c, owner, false);
            if game.attach_entering.is_some_and(|(a, _, _)| a == c) {
                game.attach_entering = None;
            }
        }
    }
    game.entering_together.clear();
    if game.pending.len() > pending_before + 1 {
        let mut fired = game.pending.split_off(pending_before);
        let key = |g: &Game, t: &StackItem| {
            let event = t.entering.unwrap_or(t.card);
            let at = entering.iter().position(|c| *c == event).unwrap_or(entering.len());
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

/// Checks whether an Aura enchantment card's spell target filter matches `to`.
fn can_attach(game: &Game, you: Seat, card: ObjId, to: ObjId) -> bool {
    if !game.obj(card).is(CardType::Enchantment) {
        return false;
    }
    game.obj(card).def.spell.targets.iter().any(|t| match t {
        TargetDef::TargetPermanent { filter, .. } => game.filter_matches(filter, you, Some(card), to),
        t => possible_targets(game, you, t, Some(card)).1.contains(&to),
    })
}
