//! Tempt with Reflections: "Tempting offer: Choose target creature you control. Create a token that's a copy of
//! that creature. Each opponent may create a token that's a copy of that creature. For each opponent who does,
//! create a token that's a copy of that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemptWithReflections.TemptWithReflectionsEffect", apply)];

/// Creates a token copy of the targeted creature (or its LKI), asks each opponent in turn order starting with the
/// active player whether they want a copy, then creates a copy for each consenting opponent and an extra copy for
/// the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    let perm_name = game.obj(perm).name().to_string();
    token_copy(game, d, perm, you, None);
    if d.stopped() {
        return None;
    }
    let start = game.active.unwrap_or(you);
    let mut said_yes: Vec<Seat> = Vec::new();
    for k in 0..game.seats() {
        let p = (start + k) % game.seats();
        if p == you || game.player(p).lost {
            continue;
        }
        let yes = choose_use(game, d, p, "Create a copy of target creature for you?")?;
        let decision = if yes {
            said_yes.push(p);
            " chooses to copy "
        } else {
            " won't copy "
        };
        if log::kept(game) {
            let line = format!("{}{decision}{perm_name}", log::player(p));
            log::inform(game, line);
        }
    }
    for p in said_yes {
        token_copy(game, d, perm, p, None);
        if d.stopped() {
            return None;
        }
        token_copy(game, d, perm, you, None);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
