use super::syntax::{Scopes, Uses};
use std::collections::{BTreeMap, BTreeSet};

// fplint: allow(struct-lifetime): resolved segments borrow the immutable token stream or module path during one scan.
pub(super) enum Resolved<'a> {
    External(Vec<&'a str>),
    Crate(Vec<&'a str>),
    Local(usize, Vec<&'a str>),
}

#[derive(Clone, Copy)]
// fplint: allow(struct-lifetime): the import table references use-tree tokens owned by the caller.
struct Import<'r, 'a> {
    parts: &'r [&'a str],
    absolute: bool,
}

type Seen<'a> = BTreeSet<(usize, &'a str)>;

// fplint: allow(struct-lifetime): lexical resolution shares the caller-owned scopes and use trees without cloning them.
pub(super) struct Imports<'a> {
    scopes: &'a Scopes,
    module: &'a [String],
    aliases: BTreeMap<(usize, &'a str), Import<'a, 'a>>,
    globs: BTreeMap<usize, Vec<Import<'a, 'a>>>,
}

impl<'a> Imports<'a> {
    pub(super) fn new(scopes: &'a Scopes, uses: &'a Uses<'a>, module: &'a [String]) -> Self {
        let mut result = Self {
            scopes,
            module,
            aliases: BTreeMap::new(),
            globs: BTreeMap::new(),
        };
        for (at, item) in uses {
            if let Some(scope) = scopes.at(*at) {
                for (parts, alias) in &item.leaves {
                    let import = Import {
                        parts,
                        absolute: item.absolute,
                    };
                    match *alias {
                        "_" => {}
                        "*" => result.globs.entry(scope).or_default().push(import),
                        name => {
                            result.aliases.insert((scope, name), import);
                        }
                    }
                }
            }
        }
        result
    }

    pub(super) fn resolve(
        &self,
        at: usize,
        parts: &[&'a str],
        absolute: bool,
    ) -> Option<Resolved<'a>> {
        let root = *parts.first()?;
        if !absolute && self.scopes.is_generic(at, root) {
            return None;
        }
        self.resolve_path(
            self.scopes.at(at)?,
            Import { parts, absolute },
            None,
            &mut Seen::new(),
        )
    }

    pub(super) fn glob_paths(&self, at: usize) -> Vec<Resolved<'a>> {
        let mut result = Vec::new();
        let mut current = self.scopes.at(at);
        while let Some(scope) = current {
            if let Some(imports) = self.globs.get(&scope) {
                for import in imports {
                    result.extend(self.resolve_path(scope, *import, None, &mut Seen::new()));
                }
            }
            current = self.scopes.enclosing(scope);
        }
        result
    }

    fn resolve_path(
        &self,
        scope: usize,
        import: Import<'_, 'a>,
        own: Option<(usize, &'a str)>,
        seen: &mut Seen<'a>,
    ) -> Option<Resolved<'a>> {
        let (&head, tail) = import.parts.split_first()?;
        if import.absolute {
            return Some(Resolved::External(import.parts.to_vec()));
        }
        match head {
            "crate" => return self.crate_path(tail, seen),
            "self" => return self.follow(self.scopes.module(scope), tail, seen),
            "super" => return self.super_path(self.scopes.module(scope), import.parts, seen),
            _ => {}
        }
        let mut current = Some(scope);
        while let Some(scope) = current {
            let bound = self.scopes.has_type(scope, head)
                || self.scopes.child_module(scope, head).is_some()
                || self.scopes.has_external_module(scope, head);
            if bound || own != Some((scope, head)) && self.aliases.contains_key(&(scope, head)) {
                return self.follow(scope, import.parts, seen);
            }
            current = self.scopes.enclosing(scope);
        }
        Some(Resolved::External(import.parts.to_vec()))
    }

    fn follow(&self, scope: usize, parts: &[&'a str], seen: &mut Seen<'a>) -> Option<Resolved<'a>> {
        let Some((&head, tail)) = parts.split_first() else {
            return Some(Resolved::Local(scope, Vec::new()));
        };
        if let Some(child) = self.scopes.child_module(scope, head) {
            return self.follow(child, tail, seen);
        }
        if self.scopes.has_type(scope, head) || self.scopes.has_external_module(scope, head) {
            return Some(Resolved::Local(scope, parts.to_vec()));
        }
        let key = (scope, head);
        let Some(import) = self.aliases.get(&key) else {
            return Some(Resolved::Local(scope, parts.to_vec()));
        };
        if !seen.insert(key) {
            return None;
        }
        let resolved = self.resolve_path(scope, *import, Some(key), seen);
        seen.remove(&key);
        match resolved? {
            Resolved::External(mut path) => {
                path.extend_from_slice(tail);
                Some(Resolved::External(path))
            }
            Resolved::Crate(mut path) => {
                path.extend_from_slice(tail);
                self.crate_path(&path, seen)
            }
            Resolved::Local(target, mut path) => {
                if tail.is_empty() || !path.is_empty() {
                    path.extend_from_slice(tail);
                    Some(Resolved::Local(target, path))
                } else {
                    self.follow(target, tail, seen)
                }
            }
        }
    }

    fn crate_path(&self, parts: &[&'a str], seen: &mut Seen<'a>) -> Option<Resolved<'a>> {
        if let Some(tail) = parts.get(self.module.len()..).filter(|_| {
            self.module
                .iter()
                .zip(parts)
                .all(|(left, right)| left == right)
        }) {
            self.follow(0, tail, seen)
        } else {
            Some(Resolved::Crate(parts.to_vec()))
        }
    }

    fn super_path(
        &self,
        mut scope: usize,
        mut parts: &[&'a str],
        seen: &mut Seen<'a>,
    ) -> Option<Resolved<'a>> {
        let mut file_module = self.module;
        while let Some(tail) = parts.strip_prefix(&["super"]) {
            if let Some(parent) = self.scopes.parent_module(scope) {
                scope = parent;
            } else {
                file_module = file_module.get(..file_module.len().checked_sub(1)?)?;
            }
            parts = tail;
        }
        if file_module == self.module {
            self.follow(scope, parts, seen)
        } else {
            let mut path: Vec<&str> = file_module.iter().map(String::as_str).collect();
            path.extend_from_slice(parts);
            self.crate_path(&path, seen)
        }
    }
}
