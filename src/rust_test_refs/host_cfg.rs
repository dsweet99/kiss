use syn::Attribute;

#[must_use]
pub fn attrs_active_on_host(attrs: &[Attribute]) -> bool {
    attrs.iter().all(|attribute| {
        if !attribute.path().is_ident("cfg") {
            return true;
        }
        attribute
            .parse_args::<syn::Meta>()
            .map_or(true, |meta| eval_cfg_meta(&meta) != Some(false))
    })
}

fn eval_cfg_meta(meta: &syn::Meta) -> Option<bool> {
    match meta {
        syn::Meta::Path(path) if path.is_ident("test") => Some(true),
        syn::Meta::Path(path) if path.is_ident("windows") => Some(cfg!(windows)),
        syn::Meta::Path(path) if path.is_ident("unix") => Some(cfg!(unix)),
        syn::Meta::NameValue(pair) => eval_target_pair(pair),
        syn::Meta::List(list) if list.path.is_ident("not") => {
            syn::parse2::<syn::Meta>(list.tokens.clone())
                .ok()
                .and_then(|inner| eval_cfg_meta(&inner))
                .map(|value| !value)
        }
        syn::Meta::List(list) if list.path.is_ident("any") => fold_cfg_metas(&list.tokens, true),
        syn::Meta::List(list) if list.path.is_ident("all") => fold_cfg_metas(&list.tokens, false),
        _ => None,
    }
}

fn eval_target_pair(pair: &syn::MetaNameValue) -> Option<bool> {
    let syn::Expr::Lit(syn::ExprLit {
        lit: syn::Lit::Str(value),
        ..
    }) = &pair.value
    else {
        return None;
    };
    let host = if pair.path.is_ident("target_os") {
        std::env::consts::OS
    } else if pair.path.is_ident("target_family") {
        std::env::consts::FAMILY
    } else if pair.path.is_ident("target_arch") {
        std::env::consts::ARCH
    } else {
        return None;
    };
    Some(value.value() == host)
}

fn fold_cfg_metas(tokens: &proc_macro2::TokenStream, deciding: bool) -> Option<bool> {
    let mut undecided = false;
    for meta in punctuated_cfg_metas(tokens)? {
        match eval_cfg_meta(&meta) {
            Some(value) if value == deciding => return Some(deciding),
            Some(_) => {}
            None => undecided = true,
        }
    }
    (!undecided).then_some(!deciding)
}

fn punctuated_cfg_metas(tokens: &proc_macro2::TokenStream) -> Option<Vec<syn::Meta>> {
    use syn::parse::Parser;
    use syn::punctuated::Punctuated;
    Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated
        .parse2(tokens.clone())
        .ok()
        .map(|items| items.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::attrs_active_on_host;

    fn active(cfg: &str) -> bool {
        let file = syn::parse_file(&format!("#[cfg({cfg})]\nfn gated() {{}}\n")).unwrap();
        let syn::Item::Fn(item) = &file.items[0] else {
            panic!("expected a function");
        };
        attrs_active_on_host(&item.attrs)
    }

    #[test]
    fn target_predicates_match_the_host() {
        let os = std::env::consts::OS;
        let family = std::env::consts::FAMILY;
        let arch = std::env::consts::ARCH;
        assert!(active(&format!("target_os = \"{os}\"")));
        assert!(!active("target_os = \"no_such_os\""));
        assert!(active(&format!("target_family = \"{family}\"")));
        assert!(!active("target_family = \"no_such_family\""));
        assert!(active(&format!("target_arch = \"{arch}\"")));
        assert!(!active("target_arch = \"no_such_arch\""));
    }

    #[test]
    fn test_builds_satisfy_cfg_test() {
        assert!(active("test"));
        assert!(!active("not(test)"));
        assert!(active("all(test, not(target_os = \"no_such_os\"))"));
    }

    #[test]
    fn negating_an_undecidable_predicate_stays_active() {
        assert!(active("feature = \"extra\""));
        assert!(active("not(feature = \"extra\")"));
        assert!(active("not(debug_assertions)"));
    }

    #[test]
    fn combinators_stay_undecided_only_without_a_deciding_operand() {
        assert!(active("any(feature = \"a\", target_os = \"no_such_os\")"));
        assert!(!active("all(feature = \"a\", target_os = \"no_such_os\")"));
        assert!(active(
            "not(any(feature = \"a\", target_os = \"no_such_os\"))"
        ));
        assert!(!active("any()"));
        assert!(active("all()"));
    }
}
