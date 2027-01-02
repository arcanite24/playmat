//! The live AI and long runs of identical triggers (a big Scute Swarm landfall). Thinking about every copy takes
//! about a second each and spends the turn's thinking time, so what's left of the turn is played on quick answers.
//! A search on the first copy plays on through the run, so once the AI passes, it passes the next copies too, and
//! thinks again each time the run has halved, at the last copy, or as soon as something it cares about has changed.

use crate::skips::{stack_effect_key, StackEffectKey};
use playmat_engine::card::CardType;
use playmat_engine::state::{Game, ObjId, Seat, StackItem};

/// A run one AI seat has passed on, and the game as it was when it last thought about it
#[derive(Clone, Debug)]
struct Run {
    key: StackEffectKey,
    turn: u32,
    /// the stack's size at the last pass: each copy is passed once
    seen_len: usize,
    /// what's under the run
    bottom: usize,
    /// it thinks again with this many copies left
    think_at: usize,
    playable: Vec<ObjId>,
    /// every player's life and counters (poison)
    players: Vec<(i32, Vec<(String, i32)>)>,
    /// its permanents, and what each creature has left: power, and toughness less damage
    permanents: Vec<(ObjId, Option<(i32, i32)>)>,
    /// the copy's numbers: the next one may hit harder (Warstorm Surge)
    size: Vec<i32>,
}

/// Each AI seat's run
#[derive(Clone, Debug, Default)]
pub struct AiRuns(Vec<Option<Run>>);

impl AiRuns {
    /// The AI thought about the top of the stack and passed: the copies under it may pass without a think
    pub fn arm(&mut self, game: &Game, seat: Seat, playable: &[ObjId]) {
        if self.0.len() <= seat {
            self.0.resize(seat + 1, None);
        }
        self.0[seat] = None;
        let Some(top) = game.stack.last() else { return };
        let key = stack_effect_key(game, top);
        let copies = game.stack.iter().rev().take_while(|i| stack_effect_key(game, i) == key).count();
        if copies < 2 {
            return;
        }
        self.0[seat] = Some(Run {
            key,
            turn: game.turn,
            seen_len: game.stack.len(),
            bottom: game.stack.len() - copies,
            think_at: copies / 2,
            playable: sorted(playable),
            players: game.players.iter().map(|p| (p.life, p.counters.clone())).collect(),
            permanents: game
                .battlefield
                .iter()
                .filter(|id| game.obj(**id).controller == seat)
                .map(|id| (*id, body(game, *id)))
                .collect(),
            size: size(game, top),
        });
    }

    /// Whether the AI passes this priority without a think: the next copy of a run it passed on, nothing changed
    pub fn passes(&mut self, game: &Game, seat: Seat, playable: &[ObjId]) -> bool {
        let Some(slot) = self.0.get_mut(seat) else { return false };
        let same = slot.as_mut().is_some_and(|run| {
            let len = game.stack.len();
            let next = game.turn == run.turn
                && len < run.seen_len
                && len > run.bottom + run.think_at
                && game.stack.last().is_some_and(|top| stack_effect_key(game, top) == run.key);
            run.seen_len = len;
            next && !run.changed(game, seat, playable)
        });
        if !same {
            *slot = None;
        }
        same
    }
}

impl Run {
    fn changed(&self, game: &Game, seat: Seat, playable: &[ObjId]) -> bool {
        self.playable != sorted(playable)
            || self.players.len() != game.players.len()
            || self.players.iter().zip(game.players.iter()).any(|((life, counters), p)| {
                // a quarter of the life it had, or any of it when little is left
                let lost = life - p.life;
                (lost > 0 && !p.lost && (p.life <= 5 || lost * 4 >= *life)) || *counters != p.counters
            })
            || game.stack.last().is_some_and(|top| size(game, top) != self.size)
            || self.permanents.iter().any(|(id, was)| {
                !game.battlefield.contains(id)
                    || game.obj(*id).controller != seat
                    || was.zip(body(game, *id)).is_some_and(|(was, now)| now.0 < was.0 || now.1 < was.1)
            })
    }
}

fn sorted(ids: &[ObjId]) -> Vec<ObjId> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids
}

/// A creature's power, and its toughness less the damage on it
fn body(game: &Game, id: ObjId) -> Option<(i32, i32)> {
    game.has_type(id, CardType::Creature).then(|| {
        let (power, toughness) = game.power_toughness(id);
        (power, toughness - game.obj(id).damage)
    })
}

/// The numbers a trigger's effect may count: its own, and the power, toughness and mana value of the objects it's about
fn size(game: &Game, item: &StackItem) -> Vec<i32> {
    let mut out = vec![item.x, item.lki_power.unwrap_or(-1), item.lki_toughness.unwrap_or(-1), item.died_counters];
    out.extend(item.sacrificed_stats);
    out.extend(&item.target_amounts);
    let about = [
        Some(item.card),
        item.entering,
        item.cast_spell,
        item.died.map(|(id, _)| id),
        item.left,
        item.sacrificed_permanent,
        item.discarded,
    ];
    for id in about.into_iter().flatten() {
        let (power, toughness) = game.power_toughness(id);
        out.extend([power, toughness, game.obj(id).def.cost.mana_value() as i32]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use playmat_ai::duel::{new_duel, Deck};
    use playmat_engine::state::{StackItem, Step, Zone};
    use std::sync::Arc;

    const AI: Seat = 1;

    /// `n` identical triggers of seat 0's on the stack; both players have a creature
    fn game(n: usize) -> (Game, [ObjId; 2]) {
        let deck = Deck::parse("d", "20 Forest\n40 Llanowar Elves");
        let mut g = new_duel(&playmat_engine::cards(), [&deck, &deck], 1, 0).unwrap();
        (g.turn, g.step, g.active) = (3, Some(Step::PrecombatMain), Some(0));
        let [mine, ais] = [0, AI].map(|seat| {
            let id = *g.players[seat].library.iter().find(|id| g.obj(**id).name() == "Llanowar Elves").unwrap();
            g.move_to(id, Zone::Battlefield);
            id
        });
        for _ in 0..n {
            Arc::make_mut(&mut g.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(mine, 0) });
        }
        (g, [mine, ais])
    }

    /// Resolves the run, the AI always passing, `each` applied after every copy: the copies left at each think
    fn thinks(n: usize, mut each: impl FnMut(&mut Game, &mut Vec<ObjId>)) -> Vec<usize> {
        let (mut g, _) = game(n);
        let (mut runs, mut out, mut playable) = (AiRuns::default(), Vec::new(), vec![ObjId(7)]);
        while !g.stack.is_empty() {
            if !runs.passes(&g, AI, &playable) {
                out.push(g.stack.len());
                runs.arm(&g, AI, &playable);
            }
            Arc::make_mut(&mut g.stack).pop();
            each(&mut g, &mut playable);
        }
        out
    }

    #[test]
    fn thinks_each_time_the_run_halves_and_at_the_last_copy() {
        assert_eq!(thinks(24, |_, _| {}), [24, 12, 6, 3, 1]);
        assert_eq!(thinks(100, |_, _| {}), [100, 50, 25, 12, 6, 3, 1]);
        assert_eq!(thinks(2, |_, _| {}), [2, 1]);
        assert_eq!(thinks(1, |_, _| {}), [1]);
    }

    #[test]
    fn thinks_again_when_its_options_change() {
        // (it finds a play with 20 copies left, and halves from there)
        let found = thinks(24, |g, playable| {
            if g.stack.len() == 20 {
                playable.push(ObjId(8));
            }
        });
        assert_eq!(found, [24, 20, 10, 5, 2, 1]);
        // the same plays in another order are no change
        assert_eq!(thinks(8, |_, playable| playable.reverse()), [8, 4, 2, 1]);
    }

    #[test]
    fn thinks_again_as_a_drain_gets_dangerous() {
        // 20 life, one a copy: a quarter gone (15, 11, 8, 6), then every copy from 5 life down
        let drained = thinks(40, |g, _| g.player_mut(AI).life -= 1);
        assert_eq!(drained[..5], [40, 35, 31, 28, 26]);
        assert!((21..=25).all(|left| drained.contains(&left)), "{drained:?}");
        // the opponent's life counts too: it may be able to finish them
        assert!(thinks(40, |g, _| g.player_mut(0).life -= 1).contains(&21));
        // life gained is no reason
        assert_eq!(thinks(8, |g, _| g.player_mut(0).life += 5), [8, 4, 2, 1]);
    }

    #[test]
    fn thinks_again_when_it_loses_a_permanent() {
        let (mut g, [_, ais]) = game(24);
        let mut runs = AiRuns::default();
        runs.arm(&g, AI, &[]);
        Arc::make_mut(&mut g.stack).pop();
        assert!(runs.passes(&g, AI, &[]));
        Arc::make_mut(&mut g.stack).pop();
        Arc::make_mut(&mut g.battlefield).retain(|id| *id != ais);
        assert!(!runs.passes(&g, AI, &[]));
        // the run is over until it thinks again
        Arc::make_mut(&mut g.stack).pop();
        assert!(!runs.passes(&g, AI, &[]));
    }

    #[test]
    fn thinks_again_when_its_creature_is_worn_down() {
        let (mut g, [_, ais]) = game(24);
        let mut runs = AiRuns::default();
        runs.arm(&g, AI, &[]);
        Arc::make_mut(&mut g.stack).pop();
        g.obj_mut(ais).tapped = true;
        assert!(runs.passes(&g, AI, &[]));
        Arc::make_mut(&mut g.stack).pop();
        g.obj_mut(ais).damage = 1;
        assert!(!runs.passes(&g, AI, &[]));
    }

    #[test]
    fn thinks_again_before_a_bigger_copy() {
        let (mut g, _) = game(24);
        Arc::make_mut(&mut g.stack)[21].x = 20;
        let mut runs = AiRuns::default();
        runs.arm(&g, AI, &[]);
        Arc::make_mut(&mut g.stack).pop();
        assert!(runs.passes(&g, AI, &[]));
        Arc::make_mut(&mut g.stack).pop();
        assert!(!runs.passes(&g, AI, &[]));
    }

    #[test]
    fn thinks_about_anything_else() {
        let start = || {
            let (g, ids) = game(24);
            let mut runs = AiRuns::default();
            runs.arm(&g, AI, &[]);
            (g, ids, runs)
        };
        // a response on top of the run
        let (mut g, [mine, _], mut runs) = start();
        Arc::make_mut(&mut g.stack).push(StackItem::spell(mine, 0));
        assert!(!runs.passes(&g, AI, &[]));
        // the same copy again, nothing resolved
        let (g, _, mut runs) = start();
        assert!(!runs.passes(&g, AI, &[]));
        // a poison counter
        let (mut g, _, mut runs) = start();
        Arc::make_mut(&mut g.stack).pop();
        g.player_mut(AI).counters.push(("poison".into(), 1));
        assert!(!runs.passes(&g, AI, &[]));
        // a different turn
        let (mut g, _, mut runs) = start();
        Arc::make_mut(&mut g.stack).pop();
        g.turn += 1;
        assert!(!runs.passes(&g, AI, &[]));
        // another ability on the stack in its place
        let (mut g, [mine, _], mut runs) = start();
        Arc::make_mut(&mut g.stack).truncate(20);
        Arc::make_mut(&mut g.stack).push(StackItem { ability: Some((1, 0)), ..StackItem::spell(mine, 0) });
        assert!(!runs.passes(&g, AI, &[]));
        // another seat's run is its own
        let (mut g, _, mut runs) = start();
        Arc::make_mut(&mut g.stack).pop();
        assert!(!runs.passes(&g, 0, &[]));
        assert!(runs.passes(&g, AI, &[]));
    }
}
