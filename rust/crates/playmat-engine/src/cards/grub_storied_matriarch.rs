//! Grub, Storied Matriarch (back face: Grub, Notorious Auntie): "Whenever Grub attacks, you may blight 1. If you do,
//! create a tapped and attacking token that's a copy of the blighted creature, except it has 'At the beginning of the
//! end step, sacrifice this token.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GrubStoriedMatriarch.GrubStoriedMatriarchEffect", apply)];

/// Optionally blights 1 (chooses a creature you control and puts a -1/-1 counter on it as a cost). If a creature is
/// blighted, creates a tapped and attacking token copy of it with an end-step sacrifice triggered ability.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures = controlled_creatures(game, you);
    if creatures.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Blight 1?")? {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&blighted) = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?.first() else {
        return Some(());
    };
    let n = counters_to_add(game, blighted, "-1/-1", 1, Some(you), false);
    game.obj_mut(blighted).add_counters("-1/-1", n);
    counters_put_triggers(game, blighted, "-1/-1", n, Some(you));

    let sac_ability = AbilityDef::TriggeredAbility {
        on: Trigger::StepBegins {
            step: "end".into(),
            who: "you".into(),
            graveyard: false,
            suspended: false,
            command: false,
        },
        effects: vec![EffectDef::SacrificeSourceEffect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "At the beginning of your end step, sacrifice {this}.".into(),
    };
    let mods = |def: &mut CardDef| {
        def.abilities.push(sac_ability.clone());
    };
    let made = token_copy_modified(game, d, blighted, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    for tok in made {
        if game.obj(tok).zone != Zone::Battlefield {
            continue;
        }
        game.obj_mut(tok).tapped = true;
        if game.active == Some(you) {
            let defender = game.opponent(you);
            let pw = choose_defender(game, d, you, defender)?;
            let o = game.obj_mut(tok);
            o.attacking = Some(defender);
            o.attacking_pw = pw;
            join_combat(game, tok);
        }
    }
    Some(())
}
