//! I'm a Doctor, Not a . . .: "Put a +1/+1 counter on target creature you control. Untap it. Until end of turn, it gets
//! +1/+1 and becomes a Doctor."
//!
//! `BecomesCreatureTypeTargetEffect(Duration.EndOfTurn, SubType.DOCTOR)`: replaces all creature subtypes on the
//! target permanent with the given subtype until end of turn, preserving non-creature subtypes.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BecomesCreatureTypeTargetEffect",
    affects,
    Layer::SetSubTypes(set_subtypes),
)
.args(&["one_of:Duration.EndOfTurn", "text"])];

/// Matches the resolved target while it remains on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Keeps non-creature subtypes and replaces creature subtypes with the TitleCase subtype from `cx.args[1]`.
fn set_subtypes(game: &Game, cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let sub = parse_subtype(cx.args.get(1)?)?;
    let mut kept: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !kept.iter().any(|s| s == &sub) {
        kept.push(sub);
    }
    Some(kept)
}

/// Converts `"SubType.DOCTOR"` or `"SubType.TIME_LORD"` into TitleCase (`"Doctor"`, `"Time Lord"`).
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
