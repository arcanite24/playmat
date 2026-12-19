//! Twins of Discord: "Whenever you attack, choose odd or even. Creatures with mana value of that quality can't block
//! this turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_BLOCK: &str = "TwinsOfDiscord.TwinsOfDiscordCantBlock";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TwinsOfDiscord.TwinsOfDiscordEffect", apply),
    Handler::restriction(CANT_BLOCK, cant_block_applies, &[Restrict::CantBlock(always_true)]),
];

/// Prompts the controller to choose odd or even and prevents creatures with mana value of that parity from blocking
/// this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let odd = choose_use(game, d, you, "Odd or even?")?;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_BLOCK})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: vec![(Target::Player(usize::from(odd)), 0)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

/// Applies to creatures whose mana value matches the chosen parity (odd when the marker seat is 1, even when 0).
fn cant_block_applies(game: &Game, cx: &StaticCx, blocker: ObjId) -> bool {
    if !game.has_type(blocker, CardType::Creature) {
        return false;
    }
    let Some((Target::Player(flag), _)) = cx.targets.first() else {
        return false;
    };
    let want_odd = *flag == 1;
    let is_odd = game.obj(blocker).def.mana_value() % 2 == 1;
    is_odd == want_odd
}

fn always_true(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
