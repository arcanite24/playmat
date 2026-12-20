//! Slippery Bogbonder: "When Slippery Bogbonder enters the battlefield, put a hexproof counter on
//! target creature. Then move any number of counters from among creatures you control onto that
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SlipperyBogbonder.SlipperyBogbonderEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            *o != creature
                && game.obj(*o).controller == you
                && game.has_type(*o, CardType::Creature)
                && game.obj(*o).counters.iter().any(|(_, v)| *v > 0)
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 0, usize::MAX, "")?;
    if chosen.is_empty() {
        return Some(());
    }
    let mut moves: Vec<(ObjId, Vec<(String, i32)>)> = Vec::new();
    for p in chosen {
        if p == creature || game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let kinds = java_hash_order(
            game.obj(p).counters.iter().filter(|(_, n)| *n > 0).map(|(c, _)| c.clone()).collect(),
        );
        let mut plan = Vec::new();
        for kind in kinds {
            let max = game.obj(p).counter(&kind);
            if max <= 0 {
                continue;
            }
            let num = loop {
                match ask(game, d, you, &Query::Amount { min: 0, max }) {
                    Answer::Int(v) if (0..=max).contains(&v) => break v,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            if num > 0 {
                plan.push((kind, num));
            }
        }
        moves.push((p, plan));
    }
    for (p, plan) in moves {
        if game.obj(p).zone != Zone::Battlefield || game.obj(creature).zone != Zone::Battlefield {
            continue;
        }
        for (kind, num) in plan {
            let added = add_counters_by(game, creature, &kind, num, Some(you));
            if added > 0 {
                let o = game.obj_mut(p);
                let mut take = num;
                for (name, count) in o.counters.iter_mut() {
                    if name == &kind && take > 0 && *count > 0 {
                        let d_n = (*count).min(take);
                        *count -= d_n;
                        take -= d_n;
                    }
                }
                o.counters.retain(|(_, c)| *c != 0);
            }
        }
    }
    Some(())
}
