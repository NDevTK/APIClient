//! What the text of a direct `eval` declares outside of it.

use crate::lexer::SyntaxError;
use renderer_content::source::{Entry, Site};
use renderer_content::store::{Name, Store};
use renderer_content::tree::{Declared, Meaning, Node, ScopeKind, Tree};

/// ECMAScript §19.2.1.3 EvalDeclarationInstantiation ( body, varEnv, lexEnv, privateEnv, strict ), steps 3 to 8 and 13: a variable
/// that a lexical declaration between the call and its function is in the way of is an error, and the copy of a block's function is
/// left out.
pub fn declare(store: &Store, entry: &Entry, tree: &mut Tree) -> Result<(), SyntaxError> {
    let site = match entry {
        Entry::Eval(around) => around.site,
        _ => None,
    };
    let Some(site) = site else {
        return Ok(());
    };
    let mut left_out = Vec::new();
    for global in &tree.globals {
        if is_free(store, site, global.name) {
            continue;
        }
        if !global.is_copy {
            let name = store.text(global.name);
            let text = format!("Identifier '{name}' has already been declared");
            return Err(SyntaxError::new(0, text));
        }
        left_out.push(global.name);
    }
    tree.globals
        .retain(|global| !left_out.contains(&global.name));
    for i in 0..tree.hoists.len() {
        let is_out = match tree.node(tree.hoists[i].to) {
            Node::Identifier {
                name,
                meaning: Meaning::Free | Meaning::AskedFree,
            } => left_out.contains(&name),
            _ => false,
        };
        if is_out {
            tree.hoists[i].to = 0;
        }
    }
    Ok(())
}

/// Whether a variable of the name can be declared from there.
fn is_free(store: &Store, site: Site, name: Name) -> bool {
    let mut at = Some(site);
    while let Some(site) = at {
        let source = store.source(site.source);
        let scope = &source.tree.scopes[site.scope as usize];
        let function = &source.tree.functions[scope.function as usize];
        let declared = source.binding(site.scope, name);
        let declared = declared.map(|binding| source.tree.bindings[binding as usize].declared);
        let declared = declared.filter(|declared| *declared != Declared::Itself);
        match scope.kind {
            // Its lexical declarations are asked for as the text runs.
            ScopeKind::Script => return true,
            ScopeKind::Function | ScopeKind::Arrow if function.body_scope != function.scope => {
                // The parameters are declared inside of where the variables of their expressions are.
                return declared.is_none();
            }
            ScopeKind::Function
            | ScopeKind::Arrow
            | ScopeKind::Body
            | ScopeKind::Initializer
            | ScopeKind::Module => return !declared.is_some_and(Declared::is_lexical),
            ScopeKind::Eval if function.strict => {
                return !declared.is_some_and(Declared::is_lexical);
            }
            // §B.3.4 VariableStatements in Catch Blocks.
            ScopeKind::Catch { .. } => {}
            _ if declared.is_some() => return false,
            _ => {}
        }
        at = site.outer(store);
    }
    true
}
