//! `AddCardSubTypeTargetEffect(SubType, Duration.EndOfGame)`: target permanent gains the given
//! subtype in addition to its other types for as long as it remains on the battlefield
//! (Vronos, Masked Inquisitor). `EndOfTurn`, `Custom`, and `WhileOnBattlefield` are handled
//! directly by `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "AddCardSubTypeTargetEffect",
    apply,
)
.args(&["text", "one_of:Duration.EndOfGame"])];

/// Adds the parsed subtype to each still-legal target permanent on the battlefield via
/// `game.subtypes_while_there`, matching `EffectDef::AddCardSubTypeTargetEffect` in `rules.rs`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(subtype) = cx.args.first().and_then(|s| parse_subtype(s)) else {
        return Some(());
    };
    for o in cx.objs(0) {
        if game.obj(o).zone == Zone::Battlefield {
            let zcc = game.obj(o).zcc;
            game.subtypes_while_there.push((o, zcc, subtype.clone()));
        }
    }
    Some(())
}

/// Converts `"SubType.CONSTRUCT"` or `"SubType.TIME_LORD"` into TitleCase (`"Construct"`, `"Time Lord"`).
fn parse_subtype(arg: &str) -> Option<String> {
    let raw = arg.trim().strip_prefix("SubType.")?;
    let words: Vec<String> = raw
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars.flat_map(|c| c.to_lowercase())).collect(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        return None;
    }
    Some(words.join(" "))
}
