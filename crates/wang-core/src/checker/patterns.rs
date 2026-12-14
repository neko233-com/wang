//! Coverage is computed from resolved constants, never from spelling.
//! A guard may fail, so a guarded arm does not add coverage.
use super::*;

#[derive(PartialEq)]
enum Key {
    Any,
    Bool(bool),
    InlineSum(InlineVariant),
    Payload(u8),
    Int(i64),
    WideInt(u64),
    Enum(i64),
    Text(String),
    Sequence(Vec<Key>, Option<usize>),
    Invalid,
}

impl Key {
    fn covers(&self, other: &Key) -> bool {
        if matches!(self, Self::Any) { return true; }
        let (Self::Sequence(a, ar), Self::Sequence(b, br)) = (self, other) else {
            return self == other && !matches!(self, Self::Invalid);
        };
        if ar.is_none() {
            return br.is_none() && a.len() == b.len()
                && a.iter().zip(b).all(|(x, y)| x.covers(y));
        }
        if b.len() < a.len() { return false; }
        let prefix = ar.unwrap();
        let suffix = a.len() - prefix;
        if let Some(split) = *br {
            if split < prefix || b.len() - split < suffix { return false; }
        }
        a[..prefix].iter().zip(b).all(|(x, y)| x.covers(y))
            && a[prefix..].iter().zip(&b[b.len() - suffix..]).all(|(x, y)| x.covers(y))
    }
}

impl Checker {
    fn pattern_key(&mut self, pattern: &MatchPattern, ty: &Type, span: Span) -> Key {
        let module = self.current_module;
        match pattern {
            MatchPattern::Any => Key::Any,
            MatchPattern::InlineSum { variant, .. } => {
                if ty.direct_inline_sum().map(InlineSum::family) != Some(variant.family()) {
                    self.error_code(module, span, "E_MATCH_PATTERN",
                        format!("{} pattern requires a matching inline sum family, found {ty}", variant.pattern_name()));
                    return Key::Invalid;
                }
                Key::InlineSum(*variant)
            }
            MatchPattern::Sequence { items, rest } => {
                let elem = match ty {
                    Type::Array(t) | Type::List(t) | Type::ReadOnlyList(t) => t.as_ref(),
                    _ => {
                        self.error_code(module, span, "E_MATCH_PATTERN",
                            format!("list pattern requires an array or list, found `{ty}`"));
                        return Key::Invalid;
                    }
                };
                let keys = items.iter().map(|p| self.pattern_key(p, elem, span)).collect();
                Key::Sequence(keys, *rest)
            }
            MatchPattern::Constant(e) => {
                if let Type::PayloadEnum(key) = ty {
                    return self.payload_pattern(e, key);
                }
                let expected = matches!(e.kind, ExprKind::WideInt(_)).then_some(ty);
                let actual = self.check_expr(e, expected);
                if actual.is_error() { return Key::Invalid; }
                let key = match &e.kind {
                    ExprKind::Bool(b) if *ty == Type::Bool => Key::Bool(*b),
                    ExprKind::Int(n) if ty.is_int() => Key::Int(*n),
                    ExprKind::WideInt(n) => Key::WideInt(*n),
                    ExprKind::Str(parts) if *ty == Type::Str => {
                        let mut text = String::new();
                        for part in parts {
                            let StrSeg::Text(s) = part else {
                                self.error_code(module, e.span, "E_MATCH_PATTERN",
                                    "a string pattern cannot contain interpolation");
                                return Key::Invalid;
                            };
                            text.push_str(s);
                        }
                        Key::Text(text)
                    }
                    ExprKind::Field { .. } if matches!(ty, Type::Enum(_)) => {
                        match self.resolutions.get(e.id as usize) {
                            Some(Res::EnumVariant { value, .. }) => Key::Enum(*value),
                            _ => Key::Invalid,
                        }
                    }
                    _ => Key::Invalid,
                };
                if matches!(key, Key::Invalid) {
                    self.error_code(module, e.span, "E_MATCH_PATTERN",
                        format!("expected a constant pattern for `{ty}`; use a guard for runtime conditions"));
                } else if self.coerce(e, actual, ty).is_error() {
                    return Key::Invalid;
                }
                key
            }
        }
    }

    fn payload_pattern(&mut self, expression: &Expr, key: &str) -> Key {
        let candidate = match &expression.kind {
            ExprKind::Call { callee, args } if crate::ir::TaskOutcomeCase::is_key(key) => {
                self.outcome_pattern(callee, key).map(|case| (case, args))
            }
            ExprKind::Call { callee, args } => match self.resolve_payload_case(callee) {
                Some(Ok(case)) => Some((case, args)),
                Some(Err(())) => return Key::Invalid,
                None => None,
            },
            _ => None,
        };
        let proof = (|| {
            let (case, args) = candidate?;
            if case.enum_key() != key { return None; }
            let binding = match (case.lane().ty().is_some(), args.as_slice()) {
                (false, []) => None,
                (true, [arg]) => {
                    let ExprKind::Ident(name) = &arg.kind else { return None };
                    (name != "_").then(|| (name.clone(), arg.span))
                }
                _ => return None,
            };
            Some((case, binding))
        })();
        let Some((case, binding)) = proof else {
            self.error_code(self.current_module, expression.span, "E_PAYLOAD_ENUM_PATTERN",
                "use a case of this exact enum with () or one payload binding (_ ignores it)");
            return Key::Invalid;
        };
        let ordinal = case.ordinal();
        self.set_res(expression.id, Res::PayloadPattern { case, binding });
        Key::Payload(ordinal)
    }

    fn missing_patterns(&self, ty: &Type, covered: &[Key]) -> Vec<String> {
        if covered.contains(&Key::Any) { return Vec::new(); }
        match ty {
            Type::Bool => [false, true].into_iter()
                .filter(|v| !covered.contains(&Key::Bool(*v))).map(|v| v.to_string()).collect(),
            Type::InlineSum(layout) => layout.family().variants().into_iter()
                .filter(|variant| !covered.contains(&Key::InlineSum(*variant)))
                .map(|variant| variant.pattern_name().into()).collect(),
            Type::PayloadEnum(key) if crate::ir::TaskOutcomeCase::is_key(key) => {
                crate::ir::TaskOutcomeCase::ALL.into_iter()
                    .filter(|case| !covered.contains(&Key::Payload(case.descriptor(self.current_module).ordinal())))
                    .map(|case| format!("TaskOutcome.{}", case.name())).collect()
            }
            Type::PayloadEnum(key) => {
                let def = &self.enums[key];
                def.variants.iter().enumerate()
                    .filter(|(ordinal, _)| !covered.contains(&Key::Payload(*ordinal as u8)))
                    .map(|(_, v)| format!("{}.{}", def.name, v.name)).collect()
            }
            Type::Enum(key) => {
                let def = &self.enums[key];
                def.variants.iter().filter(|v| !covered.contains(&Key::Enum(v.value)))
                    .map(|v| format!("{}.{}", def.name, v.name)).collect()
            }
            Type::Array(_) | Type::List(_) | Type::ReadOnlyList(_) => {
                // An exact all-wildcard row covers one length. A row with
                // `..` covers every length from its minimum upward.
                let mut exact = std::collections::HashSet::new();
                let mut lower = usize::MAX;
                for pattern in covered {
                    if let Key::Sequence(items, rest) = pattern {
                        if items.iter().all(|p| matches!(p, Key::Any)) {
                            if rest.is_some() { lower = lower.min(items.len()); }
                            else { exact.insert(items.len()); }
                        }
                    }
                }
                if lower <= exact.len() && (0..lower).all(|n| exact.contains(&n)) {
                    return Vec::new();
                }
                vec!["_".into()]
            }
            _ => vec!["_".into()],
        }
    }

    pub(super) fn check_match(
        &mut self, subject: &Expr, arms: &[MatchArm], expected: Option<&Type>, span: Span,
    ) -> Type {
        let module = self.current_module;
        let diagnostics_before = self.diagnostics.len();
        let ty = settle_literal(self.check_expr(subject, None));
        if ty == Type::Void {
            self.error_code(module, subject.span, "E_MATCH_PATTERN", "cannot match a void expression");
        }
        let finite = match &ty {
            Type::Bool | Type::InlineSum(_) => Some(2),
            ty if typed_async::is_outcome(ty) => Some(crate::ir::TaskOutcomeCase::ALL.len()),
            Type::Enum(key) | Type::PayloadEnum(key) => self.enums.get(key).map(|e| e.variants.len()),
            _ => None,
        };
        let mut covered: Vec<Key> = Vec::new();
        let mut complete = false;
        let mut results = Vec::new();
        for arm in arms {
            let key = self.pattern_key(&arm.pattern, &ty, arm.span);
            let redundant = complete || covered.iter().any(|prior| prior.covers(&key));
            if redundant {
                self.error_code(module, arm.span, "E_MATCH_UNREACHABLE",
                    "unreachable match arm: earlier unguarded patterns already cover it");
            }
            let mut payload_scope = false;
            if let MatchPattern::InlineSum { variant, binding: Some((name, at)) } = &arm.pattern {
                if let Some(layout) = ty.direct_inline_sum().filter(|sum| sum.family() == variant.family()) {
                    if self.lookup_local(name).is_some() {
                        let code = match variant.family() {
                            InlineFamily::Option => "E_OPTION_PATTERN_SHADOW",
                            InlineFamily::Result => "E_RESULT_PATTERN_SHADOW",
                        };
                        self.error_code(module, *at, code,
                            format!("{} pattern binding `{name}` cannot shadow a visible local or parameter", variant.pattern_name()));
                    } else if let Some(payload) = layout.payload_type(*variant) {
                        self.scopes.push(HashMap::new());
                        self.declare(name, payload, false, *at);
                        payload_scope = true;
                    }
                }
            }
            if let MatchPattern::Constant(value) = &arm.pattern {
                if let Some(Res::PayloadPattern { case, binding: Some((name, at)) }) =
                    self.resolutions.get(value.id as usize).cloned()
                {
                    if self.lookup_local(&name).is_some() {
                        self.error_code(module, at, "E_PAYLOAD_ENUM_PATTERN",
                            format!("payload binding {name} cannot shadow a visible local or parameter"));
                    } else if let Some(payload) = case.lane().ty() {
                        self.scopes.push(HashMap::new());
                        self.declare(&name, payload, false, at);
                        payload_scope = true;
                    }
                }
            }
            if let Some(guard) = &arm.guard {
                self.check_expr(guard, Some(&Type::Bool));
            } else if !redundant && !matches!(key, Key::Invalid) {
                let sequence = matches!(key, Key::Sequence(..));
                complete = matches!(key, Key::Any);
                covered.push(key);
                // Only distinct unguarded constants count. Avoid formatting
                // the list of missing variant names on every single arm.
                complete |= finite == Some(covered.len())
                    || (sequence && self.missing_patterns(&ty, &covered).is_empty());
            }
            let result = self.check_expr(&arm.result, expected);
            if payload_scope { self.scopes.pop(); }
            if result == Type::Void {
                self.error_code(module, arm.result.span, "E_MATCH_RESULT", "a match arm must produce a value");
            }
            results.push(result);
        }
        let missing = self.missing_patterns(&ty, &covered);
        if !ty.is_error() && (!missing.is_empty() || arms.is_empty()) {
            self.error_code(module, span, "E_MATCH_MISSING",
                format!("non-exhaustive match; missing: {}", missing.join(", ")));
        }
        if let Some(ty) = expected { return ty.clone(); }
        if !crate::source::has_errors(&self.diagnostics[diagnostics_before..]) {
            self.contextualize_match_none(arms, &mut results);
        }
        // Choose a common assignable type, preserving untyped literals until
        // all branches have been seen (e.g. 0 and an int64 variable).
        let mut result = Type::Error;
        for ty in &results {
            if ty.is_error() { continue; }
            if result.is_error() || self.assignable_to(&result, ty) {
                result = ty.clone();
            } else if !self.assignable_to(ty, &result) {
                let a = settle_literal(result.clone());
                let b = settle_literal(ty.clone());
                if self.assignable_to(&a, &b) { result = b; }
                else if self.assignable_to(&b, &a) { result = a; }
            }
        }
        let result = settle_literal(result);
        for (arm, actual) in arms.iter().zip(results) {
            self.coerce(&arm.result, actual, &result);
        }
        result
    }

    fn contextualize_match_none(&mut self, arms: &[MatchArm], results: &mut [Type]) {
        let default = InlineFamily::Option.default_layout();
        let mut bare = Vec::new();
        let mut agreed = None;
        for (index, (arm, result)) in arms.iter().zip(results.iter()).enumerate() {
            let Some(layout @ InlineSum::Option(_)) = result.direct_inline_sum() else { return };
            let id = arm.result.id;
            if layout == default
                && matches!(&arm.result.kind, ExprKind::Call { args, .. } if args.is_empty())
                && matches!(
                    self.resolutions.get(id as usize),
                    Some(Res::InlineSum { variant: InlineVariant::None, layout }) if *layout == default
                )
            {
                bare.push((index, id));
            } else if agreed.is_some_and(|prior| prior != layout) {
                return;
            } else {
                agreed = Some(layout);
            }
        }
        let Some(layout) = agreed.filter(|layout| *layout != default) else { return };
        // Only the intrinsic empty constructor lacks a payload to infer.
        // Its ordinary check already resolved the name and arity in the arm
        // scope. Fill both checked slots; no guards or results are rechecked.
        let ty = layout.ty();
        for (index, id) in bare {
            results[index] = ty.clone();
            self.set_type(id, ty.clone());
            self.set_res(id, Res::InlineSum { variant: InlineVariant::None, layout });
        }
    }
}
