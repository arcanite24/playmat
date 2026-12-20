//! Animation Module:
//! "Whenever one or more +1/+1 counters are put on a permanent you control, you may pay {1}. If you do, create a 1/1
//! colorless Servo artifact creature token.
//! {3}, {T}: Choose a counter on target permanent or player. Give that permanent or player another counter of that
//! kind."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AnimationModule.AnimationModuleTriggeredAbility",
        "new CountersAddedAllTriggeredAbility(new DoIfCostPaid(new CreateTokenEffect(new ServoToken()), new GenericManaCost(1)), CounterType.P1P1, StaticFilters.FILTER_CONTROLLED_PERMANENT, TargetController.ANY, false)",
        any_batch,
    ),
    Handler::effect("AnimationModule.AnimationModuleEffect", apply),
];

/// Chooses a counter kind on the targeted permanent or player (without prompting if there is only one kind) and puts
/// another counter of that kind on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    match cx.target(0) {
        Some(Target::Obj(o)) if game.obj(o).zone == Zone::Battlefield => {
            let kinds: Vec<String> =
                game.obj(o).counters.iter().filter(|(_, k)| *k > 0).map(|(n, _)| n.clone()).collect();
            let chosen = pick_counter_kind(game, d, you, &kinds)?;
            if let Some(kind) = chosen {
                put_counters(game, o, &kind, 1, you);
            }
        }
        Some(Target::Player(p)) if !game.player(p).lost => {
            let kinds: Vec<String> =
                game.player(p).counters.iter().filter(|(_, k)| *k > 0).map(|(n, _)| n.clone()).collect();
            let chosen = pick_counter_kind(game, d, you, &kinds)?;
            if let Some(kind) = chosen {
                add_player_counter(game, p, &kind);
            }
        }
        _ => {}
    }
    Some(())
}

/// Returns the sole counter kind immediately, asks the controller to choose when there are multiple kinds, or returns
/// `Some(None)` if there are no counters.
fn pick_counter_kind(game: &mut Game, d: &mut dyn Decider, you: Seat, kinds: &[String]) -> Option<Option<String>> {
    match kinds.len() {
        0 => Some(None),
        1 => Some(Some(kinds[0].clone())),
        _ => {
            let q = Query::Choice { message: "Choose a counter".into(), choices: kinds.to_vec() };
            loop {
                match ask(game, d, you, &q) {
                    Answer::Text(t) if kinds.contains(&t) => return Some(Some(t)),
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            }
        }
    }
}

/// Adds one counter of `kind` to player `p`, dispatching through the dedicated helpers for poison and energy.
fn add_player_counter(game: &mut Game, p: Seat, kind: &str) {
    if kind == "poison" {
        add_poison(game, p, 1);
    } else if kind == "energy" {
        add_energy(game, p, 1);
    } else if let Some(c) = game.player_mut(p).counters.iter_mut().find(|(n, _)| n == kind) {
        c.1 += 1;
    } else {
        game.player_mut(p).counters.push((kind.to_string(), 1));
    }
}
