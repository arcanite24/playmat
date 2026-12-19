//! Day of the Moon: "I, II, III: Choose a creature card name, then goad all creatures with a name chosen for Day of the Moon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DayOfTheMoon.DayOfTheMoonEffect", apply)];

fn same_name(obj_name: &str, target: &str) -> bool {
    if obj_name.eq_ignore_ascii_case(target) {
        return true;
    }
    obj_name.split(" // ").any(|part| part.eq_ignore_ascii_case(target))
}

fn concat_with_and(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        2 => format!("{} and {}", names[0], names[1]),
        _ => {
            let (last, rest) = names.split_last().expect("non-empty slice");
            format!("{}, and {last}", rest.join(", "))
        }
    }
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let q = Query::Choice { message: "Creature card name".into(), choices: Vec::new() };
    let card_name = loop {
        match ask(game, d, controller, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let key_prefix = format!("__day_of_the_moon:{}:{}:", controller, cx.source.1);
    if !card_name.is_empty() {
        game.names_chosen.push((src, format!("{key_prefix}{card_name}")));
    }
    let names: Vec<String> = game
        .names_chosen
        .iter()
        .filter(|(o, _)| *o == src)
        .filter_map(|(_, v)| v.strip_prefix(&key_prefix).map(|s| s.to_string()))
        .collect();
    if names.is_empty() {
        return Some(());
    }
    if log::kept(game) {
        let src_name = game.obj(src).name().to_string();
        log::inform(game, format!("{src_name}: {}, chosen name: [{card_name}]", log::player(controller)));
    }
    if cx.source_on_battlefield(game) {
        let joined = concat_with_and(&names);
        game.obj_mut(src).add_info("NAMED_CARD", &format!("Chosen names: {joined}"));
    }
    let hits: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            game.has_type(o, CardType::Creature) && names.iter().any(|n| same_name(game.obj(o).name(), n))
        })
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    for (o, zcc) in hits {
        game.goaded.push((o, zcc, controller));
    }
    Some(())
}
