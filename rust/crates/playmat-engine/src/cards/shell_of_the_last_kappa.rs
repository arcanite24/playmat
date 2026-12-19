//! Shell of the Last Kappa: "{3}, {T}: Exile target instant or sorcery spell that targets you. {3}, {T}, Sacrifice
//! Shell of the Last Kappa: You may cast a card exiled with Shell of the Last Kappa without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ShellOfTheLastKappa.ShellOfTheLastKappaEffect", exile_spell),
    Handler::effect("ShellOfTheLastKappa.ShellOfTheLastKappaCastEffect", cast_exiled),
    Handler::predicate("ShellOfTheLastKappa.TargetYouPredicate", targets_you),
];

/// True when the spell on the stack targets `you`.
fn targets_you(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.stack
        .iter()
        .rev()
        .find(|i| i.card == id && i.ability.is_none())
        .is_some_and(|i| i.targets.iter().flatten().any(|t| *t == Target::Player(you)))
}

/// Counters target instant or sorcery spell that targets you and exiles it linked to Shell of the Last Kappa.
fn exile_spell(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let (src, zcc) = cx.source;
    if !cant_be_countered(game, spell) {
        note_countered(game, spell, src, cx.controller());
    }
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    game.move_to(spell, Zone::Exile);
    if game.obj(spell).zone == Zone::Exile {
        game.obj_mut(spell).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, spell));
    }
    Some(())
}

/// Offers to cast one card exiled with Shell of the Last Kappa without paying its mana cost.
fn cast_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let options: Vec<ObjId> =
        game.exile.iter().copied().filter(|&c| game.obj(c).exiled_with == Some(cx.source)).collect();
    let card = match options.len() {
        0 => return Some(()),
        1 => options[0],
        _ => {
            let rule = item_rule(game, cx.item);
            match choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first() {
                Some(&c) => c,
                None => return Some(()),
            }
        }
    };
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if choose_use(game, d, you, &message)? {
        cast_free(game, d, you, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
