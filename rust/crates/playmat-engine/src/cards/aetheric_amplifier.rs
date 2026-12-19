//! Aetheric Amplifier: "{4}, {T}: Choose one. Activate only as a sorcery.
//! - Double the number of each kind of counter on target permanent.
//! - Double the number of each kind of counter you have."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AethericAmplifier.AethericAmplifierDoublePermanentEffect", double_permanent),
    Handler::effect("AethericAmplifier.AethericAmplifierDoubleControllerEffect", double_controller),
];

/// Doubles the number of each kind of counter currently on the target permanent.
fn double_permanent(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let snapshot: Vec<(String, i32)> =
        game.obj(target).counters.iter().filter(|(_, n)| *n > 0).map(|(k, n)| (k.clone(), *n)).collect();
    if snapshot.is_empty() {
        return Some(());
    }
    let names = java_hash_order(snapshot.iter().map(|(k, _)| k.clone()).collect());
    for name in names {
        if let Some((_, count)) = snapshot.iter().find(|(k, _)| *k == name) {
            put_counters(game, target, &name, *count, you);
        }
    }
    Some(())
}

/// Doubles the number of each kind of counter you currently have.
fn double_controller(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let snapshot: Vec<(String, i32)> =
        game.player(you).counters.iter().filter(|(_, n)| *n > 0).map(|(k, n)| (k.clone(), *n)).collect();
    if snapshot.is_empty() {
        return Some(());
    }
    let names = java_hash_order(snapshot.iter().map(|(k, _)| k.clone()).collect());
    for name in names {
        let Some((_, count)) = snapshot.iter().find(|(k, _)| *k == name) else { continue };
        match name.as_str() {
            "poison" => add_poison(game, you, *count),
            "energy" => add_energy(game, you, *count),
            _ => {
                if let Some(entry) = game.player_mut(you).counters.iter_mut().find(|(c, _)| *c == name) {
                    entry.1 += *count;
                }
            }
        }
    }
    Some(())
}
