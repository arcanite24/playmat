//! Spellskite: "{U/P}: Change a target of target spell or ability to Spellskite."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Spellskite.SpellskiteEffect", apply)];

/// Display name for a player or object target matching XMage's `getTargetName`.
fn target_name(game: &Game, t: Target) -> String {
    match t {
        Target::Obj(id) => game.obj(id).name().to_string(),
        Target::Player(p) => log::player(p),
    }
}

/// Changes a single target of the targeted spell or ability on the stack to Spellskite if Spellskite is a legal
/// target for that slot.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let Some(target_stack_id) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().rposition(|i| i.card == target_stack_id) else {
        return Some(());
    };
    let target_item = game.stack[at].clone();
    let defs = item_target_defs(game, &target_item);
    let mut targets = target_item.targets.clone();
    let mut target_zccs = target_item.target_zcc.clone();
    let src_name = game.obj(src).name().to_string();
    let stack_name = game.stack_name(&target_item);
    let mut old_target_name: Option<String> = None;

    if targets.len() == 1 && targets[0].len() == 1 {
        if targets[0][0] == Target::Obj(src) {
            return Some(());
        }
        if let Some(tdef) = defs.first() {
            if target_legal(game, target_item.controller, tdef, Some(target_item.card), Target::Obj(src), src_zcc) {
                old_target_name = Some(target_name(game, targets[0][0]));
                targets[0][0] = Target::Obj(src);
                if let Some(zslot) = target_zccs.get_mut(0) {
                    if let Some(z) = zslot.get_mut(0) {
                        *z = src_zcc;
                    }
                }
            }
        }
    } else {
        loop {
            let mut valid_targets = false;
            for (k, group) in targets.iter_mut().enumerate() {
                if group.contains(&Target::Obj(src)) {
                    continue;
                }
                let Some(tdef) = defs.get(k) else { continue };
                if !target_legal(
                    game,
                    target_item.controller,
                    tdef,
                    Some(target_item.card),
                    Target::Obj(src),
                    src_zcc,
                ) {
                    continue;
                }
                valid_targets = true;
                for (n, slot) in group.iter_mut().enumerate() {
                    let name = target_name(game, *slot);
                    let msg = format!("Change target from {name} to {src_name}?");
                    if choose_use(game, d, you, &msg)? {
                        old_target_name = Some(name);
                        *slot = Target::Obj(src);
                        if let Some(zslot) = target_zccs.get_mut(k) {
                            if let Some(z) = zslot.get_mut(n) {
                                *z = src_zcc;
                            }
                        }
                        break;
                    }
                }
                if old_target_name.is_some() {
                    break;
                }
            }
            if !valid_targets || old_target_name.is_some() {
                break;
            }
            log::inform(game, format!("You have to select at least one target to change to {src_name}!"));
        }
    }

    if let Some(old_name) = old_target_name {
        if let Some(item) = Arc::make_mut(&mut game.stack).get_mut(at) {
            item.targets = targets;
            item.target_zcc = target_zccs;
        }
        log::inform(
            game,
            format!("{src_name}: Changed target of {stack_name} from {old_name} to {src_name}"),
        );
    } else {
        log::inform(
            game,
            format!("{src_name}: Target not changed to {src_name} because it's not a valid target for {stack_name}"),
        );
    }
    Some(())
}
