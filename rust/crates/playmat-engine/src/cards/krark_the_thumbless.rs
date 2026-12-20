//! Krark, the Thumbless: "Whenever you cast an instant or sorcery spell, flip a coin. If you lose the flip, return
//! that spell to its owner's hand. If you win the flip, copy that spell, and you may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KrarkTheThumbless.KrarkTheThumblessEffect", apply)];

/// Flips a coin for the triggering spell: on a win, copies it with optional new targets; on a loss, removes it if
/// it is a copy or returns it to its owner's hand if it is still on the stack.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spell_id = cx.item.targets.iter().flatten().find_map(|t| match t {
        Target::Obj(o) => Some(*o),
        _ => None,
    });
    let Some(id) = spell_id else {
        return Some(());
    };
    let original = game.stack.iter().rev().find(|i| i.card == id).cloned();
    if flip_coin_winnable(game, d, you, cx.source_id())? {
        if let Some(orig) = original {
            copy_spell_with(game, d, &orig, you, true, false)?;
        }
        return Some(());
    }
    if let Some(pos) = game.stack.iter().position(|i| i.card == id) {
        if game.obj(id).token {
            Arc::make_mut(&mut game.stack).remove(pos);
        } else {
            game.move_to(id, Zone::Hand);
        }
    }
    Some(())
}

/// `PlayerImpl.flipCoin(source, game, true)`: asks Heads or tails, flips, runs `FlipCoins` replacements, and logs.
fn flip_coin_winnable(game: &mut Game, d: &mut dyn Decider, controller: Seat, source: ObjId) -> Option<bool> {
    let chosen = choose_use(game, d, controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(controller);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    Some(result == chosen)
}
