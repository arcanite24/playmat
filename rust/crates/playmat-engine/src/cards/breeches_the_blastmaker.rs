//! Breeches, the Blastmaker: "Whenever you cast your second spell each turn, you may sacrifice an artifact. If you
//! do, flip a coin. When you win the flip, copy that spell. You may choose new targets for the copy. When you lose
//! the flip, Breeches, the Blastmaker deals damage equal to that spell's mana value to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BreechesTheBlastmaker.BreechesTheBlastmakerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let chosen = choose_use(game, d, you, "Heads or tails?")?;
    let result = game.rng.next_boolean();
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(you);
        log::inform(game, format!("{} chose {}", p, name(chosen)));
        log::inform(game, format!("{} flipped {}{}", p, name(result), from));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{} {} the flip{}", p, outcome, from));
    }
    let spell = cx.item.cast_spell;
    let delayed = if result == chosen {
        let fixed = spell
            .filter(|s| game.obj(*s).zone == Zone::Stack)
            .map(|s| vec![(s, game.obj(s).zcc)])
            .unwrap_or_default();
        Delayed {
            rule: "copy that spell. You may choose new targets for the copy.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::CopyTargetSpellEffect {
                keep_targets: false,
                not_legendary: false,
                abilities: false,
            }],
            source_zcc: cx.source.1,
            fixed,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        }
    } else {
        let mv = spell.map_or(0, |s| {
            let obj = game.obj(s);
            let base = obj.def.mana_value() as i32;
            let stack_x = game
                .stack
                .iter()
                .find(|i| i.card == s && i.ability.is_none() && i.delayed.is_none())
                .map_or(0, |i| i.x * obj.def.cost.x as i32);
            base + stack_x
        });
        let target = TargetDef::TargetAnyTarget {
            min: 1,
            max: 1,
            another: false,
            not_first: false,
            distribute: None,
            x_count: false,
            count: None,
        };
        Delayed {
            rule: format!("{{this}} deals {mv} damage to any target."),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::DamageTargetEffect { amount: Amount::Fixed(mv) }],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: vec![target],
            condition: None,
        }
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
