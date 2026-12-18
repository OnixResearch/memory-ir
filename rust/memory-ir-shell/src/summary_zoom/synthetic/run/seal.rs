use super::*;

pub(crate) fn committed_source_revision() -> Result<String, String> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root unavailable")?;
    verify_clean_detached(checkout)?;
    checkout_revision(checkout)
}

fn verify_clean_detached(checkout: &Path) -> Result<(), String> {
    let detached = super::super::git::command(checkout)
        .args(["symbolic-ref", "--quiet", "HEAD"])
        .output()
        .map_err(|_| "cannot verify detached source gate")?;
    if detached.status.code() != Some(1)
        || !detached.stdout.is_empty()
        || !detached.stderr.is_empty()
    {
        return Err("source gate is not detached".to_string());
    }
    let status = super::super::git::command(checkout)
        .args(["status", "--porcelain=v1", "--untracked-files=all"])
        .output()
        .map_err(|_| "cannot verify clean source gate")?;
    if !status.status.success() || !status.stdout.is_empty() || !status.stderr.is_empty() {
        return Err("source gate differs from committed HEAD".to_string());
    }
    Ok(())
}

fn checkout_revision(checkout: &Path) -> Result<String, String> {
    let head = super::super::git::command(checkout)
        .args(["rev-parse", "--verify", "HEAD"])
        .output()
        .map_err(|_| "cannot observe synthetic source revision")?;
    validated_revision(head)
}

fn validated_revision(head: std::process::Output) -> Result<String, String> {
    let revision = String::from_utf8(head.stdout)
        .map_err(|_| "invalid synthetic source revision")?
        .trim()
        .to_owned();
    if !head.status.success() {
        return Err("synthetic source revision unavailable".to_string());
    }
    if revision.len() != 40 || !revision.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("synthetic source revision unavailable".to_string());
    }
    Ok(revision)
}
