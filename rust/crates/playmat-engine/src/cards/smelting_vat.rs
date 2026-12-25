//! Smelting Vat: "{1}, {T}, Sacrifice another artifact: Reveal the top eight cards of your library. Put up to two
//! noncreature artifact cards with total mana value less than or equal to the sacrificed artifact's mana value from
//! among them onto the battlefield and the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SmeltingVat.SmeltingVatEffect", apply)];

/// Reveals the top eight cards of your library, lets you choose up to two noncreature artifact cards with total mana
/// value at most the sacrificed artifact's mana value to put onto the battlefield, and puts the rest on the bottom of
/// your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max_mv: i32 = cx
        .item
        .sacrificed
        .iter()
        .map(|p| {
            let o = game.obj(*p);
            o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
        })
        .sum();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(8).copied().collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: shown,
        });
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    if !cards.is_empty() {
        while chosen.len() < 2 {
            let sum: i32 = chosen.iter().map(|c| game.obj(*c).def.mana_value() as i32).sum();
            let left: Vec<ObjId> = cards
                .iter()
                .copied()
                .filter(|c| {
                    if chosen.contains(c) {
                        return false;
                    }
                    let def = &game.obj(*c).def;
                    def.is(CardType::Artifact)
                        && !def.is(CardType::Creature)
                        && def.mana_value() as i32 + sum <= max_mv
                })
                .collect();
            if left.is_empty() && chosen.is_empty() {
                break;
            }
            let prev = game.target_progress.take();
            game.target_progress = Some(crate::state::TargetProgress {
                chosen_players: Vec::new(),
                chosen_objs: chosen.clone(),
                can_done: true,
            });
            let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
            game.target_progress = prev;
            match answer {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => {
                    chosen.push(o);
                    if chosen.len() >= 2 {
                        break;
                    }
                    let sum: i32 = chosen.iter().map(|c| game.obj(*c).def.mana_value() as i32).sum();
                    let any_left = cards.iter().any(|c| {
                        if chosen.contains(c) {
                            return false;
                        }
                        let def = &game.obj(*c).def;
                        def.is(CardType::Artifact)
                            && !def.is(CardType::Creature)
                            && def.mana_value() as i32 + sum <= max_mv
                    });
                    if !any_left {
                        break;
                    }
                }
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => break,
            }
            if d.stopped() {
                return None;
            }
        }
    }
    if !chosen.is_empty() {
        game.entering_together = chosen.clone();
        let pending_before = game.pending.len();
        for &c in &chosen {
            if game.obj(c).zone == Zone::Library {
                enter_battlefield(game, d, c, you, false);
            }
        }
        game.entering_together.clear();
        if game.pending.len() > pending_before + 1 {
            let mut fired = game.pending.split_off(pending_before);
            let key = |g: &Game, t: &StackItem| {
                let event = t.entering.unwrap_or(t.card);
                let at = chosen.iter().position(|c| *c == event).unwrap_or(chosen.len());
                (at, g.trigger_key(t))
            };
            fired.sort_by_key(|t| key(game, t));
            game.pending.extend(fired);
        }
        if d.stopped() {
            return None;
        }
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
