pub(super) fn expected(
    sources: super::Sources<'_>,
) -> Result<super::wire::Evaluation, super::Error> {
    if sources.closure.is_empty() || sources.closure.len() > super::CLOSURE_LIMIT {
        return Err(super::Error::Closure);
    }
    for root in [sources.code, sources.data, sources.runtime] {
        check_root(root)?;
    }
    let mut roots = std::collections::BTreeSet::new();
    for root in sources.closure {
        check_root(root)?;
        if !roots.insert((*root).to_owned()) {
            return Err(super::Error::Closure);
        }
    }
    if !roots.contains(sources.runtime) {
        return Err(super::Error::Closure);
    }
    roots.insert(sources.code.to_owned());
    roots.insert(sources.data.to_owned());
    let command = format!(
        "exec '{}/bin/steel' '{}/ns_scalar_native.scm' < '{}/training.json'",
        sources.runtime, sources.code, sources.data,
    );
    let result = super::wire::Evaluation {
        addressing_mode: "content-addressed".to_owned(),
        args: vec!["-c".to_owned(), command],
        builder: "/bin/sh".to_owned(),
        dynamic_plan_outputs: Vec::new(),
        env: std::collections::BTreeMap::new(),
        inputs: roots.into_iter().collect(),
        name: "neural-scalar-materialization".to_owned(),
        outputs: vec!["tensor".to_owned(), "transcript".to_owned()],
        sandbox: "native".to_owned(),
        system: "x86_64-linux".to_owned(),
    };
    debug_assert_eq!(result.args.len(), 2);
    debug_assert!(result.env.is_empty());
    Ok(result)
}

pub(super) fn render(value: &super::wire::Evaluation) -> Result<String, super::Error> {
    let args = serde_json::to_string(&value.args).map_err(|_error| super::Error::Wire)?;
    let inputs = serde_json::to_string(&value.inputs).map_err(|_error| super::Error::Wire)?;
    // Root admission excludes Nickel interpolation, quotes, whitespace, and
    // shell operators. JSON strings in these two arrays are valid Nickel.
    Ok(format!(
        "let Derivation = import \"derivation.ncl\" in\n{{\n  name = \"neural-scalar-materialization\",\n  builder = \"/bin/sh\",\n  system = 'x86_64-linux,\n  args = {args},\n  outputs = [\"tensor\", \"transcript\"],\n  dynamic_plan_outputs = [],\n  env = {{}},\n  inputs = {inputs},\n  addressing_mode = 'content-addressed,\n  sandbox = 'native,\n}} | Derivation\n"
    ))
}

fn check_root(root: &str) -> Result<(), super::Error> {
    if root.len() > super::ROOT_LIMIT_BYTES {
        return Err(super::Error::Root);
    }
    let leaf = root.strip_prefix("/nix/store/").ok_or(super::Error::Root)?;
    let (hash, name) = leaf.split_once('-').ok_or(super::Error::Root)?;
    let is_hash = hash.len() == 32
        && hash
            .bytes()
            .all(|byte| b"0123456789abcdfghijklmnpqrsvwxyz".contains(&byte));
    let is_name = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-._=".contains(&byte));
    if !is_hash || !is_name {
        return Err(super::Error::Root);
    }
    debug_assert!(!root.contains('\''));
    debug_assert!(!root.contains('%'));
    Ok(())
}
