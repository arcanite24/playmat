//! `BecomesSubtypeAllEffect(Duration.WhileOnBattlefield, subtypes, filter, true)`: replaces all
//! creature subtypes of matching permanents with the listed subtypes while preserving non-creature
//! subtypes (Hish of the Snake Cult). The `loseOther = false` overload is handled natively in
//! `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BecomesSubtypeAllEffect",
    affects,
    Layer::SetSubTypes(set_subtypes),
)
.args(&[
    "one_of:Duration.WhileOnBattlefield",
    "text",
    "filter",
    "one_of:true",
])];

/// Matches permanents on the battlefield passing `filters[0]`.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.matches(game, 0, id)
}

/// Parses `SubType.FOO` tokens from a Java expression such as `Arrays.asList(SubType.SNAKE)`.
fn parse_subtypes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in text.split("SubType.").skip(1) {
        let ident: String = part
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if ident.is_empty() {
            continue;
        }
        let titled = ident
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut chars = w.chars();
                match chars.next() {
                    Some(first) => {
                        let mut s = first.to_ascii_uppercase().to_string();
                        s.push_str(&chars.as_str().to_ascii_lowercase());
                        s
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        if !titled.is_empty() && !out.contains(&titled) {
            out.push(titled);
        }
    }
    out
}

/// Replaces all creature subtypes with those in `args[1]`, keeping non-creature subtypes.
fn set_subtypes(game: &Game, cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let new_types = cx.args.get(1).map(|s| parse_subtypes(s)).unwrap_or_default();
    if new_types.is_empty() {
        return None;
    }
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    for st in new_types {
        if !out.iter().any(|s| s == &st) {
            out.push(st);
        }
    }
    Some(out)
}
