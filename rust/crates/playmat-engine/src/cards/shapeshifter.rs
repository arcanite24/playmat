//! Shapeshifter: "As Shapeshifter enters, choose a number between 0 and 7. At the beginning of your upkeep, you may
//! choose a number between 0 and 7. Shapeshifter's power is equal to the last chosen number and its toughness is equal
//! to 7 minus that number."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Shapeshifter.ShapeshifterEffect", choose_number),
    Handler::continuous("Shapeshifter.ShapeshifterContinuousEffect", is_source, Layer::SetPt(set_pt)),
];

const MARK_PREFIX: &str = "shapeshifter ";

fn chosen_number(game: &Game, id: ObjId) -> Option<i32> {
    game.obj(id).marks.iter().find_map(|m| m.strip_prefix(MARK_PREFIX)?.parse::<i32>().ok())
}

/// Prompts the controller to choose a number from 0 to 7 and stores it on Shapeshifter.
fn choose_number(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = (0..=7).map(|i| i.to_string()).collect();
    let q = Query::Choice { message: "Choose a number between 0 and 7".into(), choices };
    let n = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Ok(v) = t.trim().parse::<i32>() {
                    if (0..=7).contains(&v) {
                        break v;
                    }
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
    };
    let line = format!("Shapeshifter, chosen number: [{n}]");
    log::inform(game, line);
    let id = cx.source_id();
    let o = game.obj_mut(id);
    o.marks.retain(|m| !m.starts_with(MARK_PREFIX));
    o.marks.push(format!("{MARK_PREFIX}{n}"));
    let info_line = format!("Last chosen number: {n}");
    o.info.retain(|(k, _)| k != "lastChosenNumber");
    o.info.push(("lastChosenNumber".into(), info_line));
    Some(())
}

fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && chosen_number(game, id).is_some()
}

fn set_pt(game: &Game, cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let n = chosen_number(game, cx.source).unwrap_or(0);
    let _ = id;
    (n, 7 - n)
}
