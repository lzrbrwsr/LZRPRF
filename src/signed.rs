// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What makes a release one that is installed: the manifest in its one form, the two signatures over it and the keys
//! they must hold for, its dates and its number. Here no file is fetched and no one asked; the layer judges by this what it
//! starts (place.rs), and the browser judges by the same code what it offers.
//! SYNC: src/place.rs
use crate::{contain, started, sys};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

/// The public half of the release key.
pub const RELEASE_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAINHg3YnFC/5ryVmSXSX4jSb/+x8HsD8B52O07Ug75X+C lzrbrwsr-release";
/// What a release signature says it was made for: one made for anything else does not hold.
pub const RELEASE_NAMESPACE: &str = "lzrbrwsr-release";
/// The public halves of the approval keys, one OpenSSH line each; a line ending "valid-until
/// YYYY-MM-DD" holds through that day only (`approval_key_current`).
pub const APPROVAL_KEYS: [&str; 2] = [
    "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBIWKMATpVOLaAKtBC4cBWQYxOMaESOFLQrgngQ8BuBU7xm5z4JEA+a9JMkTi0dSj7FVpQZ2HhViKWh+FOcp0DVU= owner-phone",
    "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBC8gYmKCyxfiGXwWmeZZDRY2wyW1MbVBRkaDEKff8qS13flShTkVHiRkKkCCPIwmayFMNVQ9JeMqnOx5nIb1yJM= lzrbrwsr-agent valid-until 2027-02-28",
];
/// What an approval says it was made for.
pub const APPROVAL_NAMESPACE: &str = "lzrbrwsr-approval";
/// Bytes a manifest may hold.
pub const MANIFEST_MOST: usize = 4096; // DECLARED(the most a manifest of a release needs, with room)
/// Bytes a signature may hold.
pub const SIGNATURE_MOST: usize = 2048; // DECLARED(the most an SSH signature of one key needs, with room)
/// The longest a signature may say it holds, counted from when it was signed, days.
pub const SIGNED_DAYS: i64 = 400; // DECLARED(a release key signs for about a year and a month)
const DAY: i64 = 86_400;

/// The verifier container's rules: the folder with the manifest, its signature and the keys, and no more.
pub const VERIFIER: &str = "(allow file-read* (subpath (param \"WORK\")))\n(allow file-write-data (literal \"/dev/null\"))\n(allow sysctl-read (sysctl-name \"kern.hostname\"))\n(allow mach-lookup (global-name \"com.apple.system.opendirectoryd.libinfo\"))\n";

/// Days from 1970-01-01 to a date of the proleptic Gregorian calendar (timegm's arithmetic).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The digits of `text` as a number when there are exactly `n` and nothing else.
fn digits(text: &str, n: usize) -> Option<i64> {
    (text.len() == n && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok()).flatten()
}

/// approval_key_current: a key whose line ends "valid-until YYYY-MM-DD" holds through the end of that
/// day (UTC) and never after; a line without one holds until a release takes it out.
pub fn approval_key_current(key: &str, now: i64) -> bool {
    if !key.contains(" valid-until ") {
        return true;
    }
    let Some(date) = key.rsplit_once(" valid-until ").map(|(_, d)| d) else { return false };
    let parts: Vec<&str> = date.split('-').collect();
    let [y, m, d] = parts[..] else { return false };
    let (Some(y), Some(m), Some(d)) = (digits(y, 4), digits(m, 2), digits(d, 2)) else { return false };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return false; // timegm refuses a month or day out of range
    }
    now < days_from_civil(y, m, d) * DAY + DAY
}

/// Whether `key` is an ed25519 line of the release key's form (a test's key in "lzrprf try").
fn release_key_form(key: &str) -> bool {
    let mut parts = key.splitn(3, ' ');
    let (Some("ssh-ed25519"), Some(body)) = (parts.next(), parts.next()) else { return false };
    let base = body.trim_end_matches('=');
    body.len() - base.len() <= 2 && (60..=80).contains(&base.len()) && base.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/') && parts.next().map_or(true, |c| (1..=64).contains(&c.len()) && c.bytes().all(|b| (b'!'..=b'~').contains(&b)))
}

/// release_key: the key a signature must hold for. "lzrprf try" alone (`try_root`) may be given a test's
/// key in its own folder, and installs nothing.
pub fn release_key(try_root: Option<&Path>) -> String {
    let given = try_root.and_then(|root| std::fs::read_to_string(root.join("release-key.pub")).ok()).map(|t| t.lines().next().unwrap_or("").to_string());
    given.filter(|k| release_key_form(k)).unwrap_or_else(|| RELEASE_KEY.to_string())
}

/// Whether `key` is an approval key line of its form: ecdsa-sha2-nistp256, its body, a comment and a
/// valid-until date, the last two optional.
fn approval_key_form(key: &str) -> bool {
    let mut parts = key.split(' ');
    let (Some("ecdsa-sha2-nistp256"), Some(body)) = (parts.next(), parts.next()) else { return false };
    let base = body.trim_end_matches('=');
    if body.len() - base.len() > 2 || !(100..=200).contains(&base.len()) || !base.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/') {
        return false;
    }
    let rest: Vec<&str> = parts.collect();
    let comment = |c: &str| (1..=64).contains(&c.len()) && c.bytes().all(|b| (b'!'..=b'~').contains(&b));
    let date = |d: &str| d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    match rest[..] {
        [] => true,
        [c] => comment(c),
        ["valid-until", d] => date(d),
        [c, "valid-until", d] => comment(c) && date(d),
        _ => false,
    }
}

/// approval_keys: the keys an approval must hold for, those past their valid-until day left out;
/// "lzrprf try" alone may be given a test's keys in its own folder.
pub fn approval_keys(try_root: Option<&Path>, now: i64) -> Vec<String> {
    let mut keys: Vec<String> = APPROVAL_KEYS.iter().map(|k| k.to_string()).collect();
    if let Some(text) = try_root.and_then(|root| std::fs::read_to_string(root.join("approval-keys.pub")).ok()) {
        let read: Vec<String> = text.lines().filter(|l| approval_key_form(l)).map(String::from).collect();
        if !read.is_empty() {
            keys = read;
        }
    }
    keys.retain(|k| approval_key_current(k, now));
    keys
}

/// A manifest as numbers and sums.
#[derive(Debug, PartialEq)]
pub struct Manifest {
    pub release: u32,
    pub signed: i64,
    pub expires: i64,
    pub files: Vec<(String, String)>,
    /// The manifest, its signature and its approval as they were fetched: what the layer judges for itself.
    pub given: [Vec<u8>; 3],
}

impl Manifest {
    /// The SHA-256 the manifest names for `name`.
    pub fn file(&self, name: &str) -> Option<&str> {
        self.files.iter().find(|(n, _)| n == name).map(|(_, s)| s.as_str())
    }
}

/// One of the manifest's times, "WORD YYYY-MM-DDTHH:MM:SSZ", as seconds since 1970.
fn manifest_time(line: &str, word: &str) -> Option<i64> {
    let t = line.strip_prefix(word)?.strip_prefix(' ')?.strip_suffix('Z')?;
    let (date, time) = t.split_once('T')?;
    let d: Vec<&str> = date.split('-').collect();
    let c: Vec<&str> = time.split(':').collect();
    let ([y, mo, da], [h, mi, s]) = (&d[..], &c[..]) else { return None };
    let (y, mo, da, h, mi, s) = (digits(y, 4)?, digits(mo, 2)?, digits(da, 2)?, digits(h, 2)?, digits(mi, 2)?, digits(s, 2)?);
    ((1..=12).contains(&mo) && (1..=31).contains(&da) && h < 24 && mi < 60 && s < 60).then(|| days_from_civil(y, mo, da) * DAY + h * 3600 + mi * 60 + s)
}

/// manifest_read: a manifest in its one form, as numbers and sums; or why not.
pub fn manifest_read(text: &[u8]) -> Result<Manifest, &'static str> {
    const BAD: &str = "the manifest is not in its form";
    if text.len() > MANIFEST_MOST || text.last() != Some(&b'\n') || !text.iter().all(|&b| b == b'\n' || (0x20..=0x7e).contains(&b)) {
        return Err(BAD);
    }
    let text = std::str::from_utf8(text).map_err(|_| BAD)?;
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    if !(5..=36).contains(&lines.len()) || lines[0] != "lzrbrwsr release manifest 1" {
        return Err(BAD);
    }
    let release = lines[1].strip_prefix("release ").filter(|r| (1..=6).contains(&r.len()) && !r.starts_with('0') && r.bytes().all(|b| b.is_ascii_digit())).and_then(|r| r.parse().ok());
    let signed = manifest_time(lines[2], "signed").ok_or(BAD)?;
    let expires = manifest_time(lines[3], "expires").ok_or(BAD)?;
    let mut files: Vec<(String, String)> = Vec::new();
    for line in &lines[4..] {
        let (name, sum) = line.strip_prefix("file ").and_then(|r| r.split_once(' ')).ok_or(BAD)?;
        let name_ok = (1..=64).contains(&name.len()) && name.as_bytes()[0].is_ascii_alphanumeric() && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        let sum_ok = sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !name_ok || !sum_ok || files.iter().any(|(n, _)| n == name) {
            return Err(BAD);
        }
        files.push((name.into(), sum.into()));
    }
    Ok(Manifest { release: release.ok_or(BAD)?, signed, expires, files, given: Default::default() })
}

/// release_signed's checks once both signatures held: the manifest is of the published release `there`,
/// newer than `release`, signed no later than a day from `now`, not expired, holding at most
/// SIGNED_DAYS, and naming an installer. The refusal in words.
pub fn signed_checks(m: &Manifest, there: u32, release: u32, now: i64) -> Result<(), String> {
    if m.release != there {
        return Err(format!("the signed manifest is of release {}, not of the published {there}", m.release));
    }
    if there <= release {
        return Err(format!("release {there} is not newer than release {release}"));
    }
    if m.signed > now + DAY {
        return Err("it says it was signed later than this Mac says it is now".into());
    }
    if now >= m.expires {
        return Err("its signature expired".into());
    }
    if !(m.expires > m.signed && m.expires - m.signed <= SIGNED_DAYS * DAY) {
        return Err(format!("its signature says it holds longer than {SIGNED_DAYS} days"));
    }
    if m.file("install.sh").is_none() {
        return Err("the signed manifest names no installer".into());
    }
    Ok(())
}

/// The signature's form: an SSH signature block of at most SIGNATURE_MOST bytes.
pub fn signature_form(signature: &str) -> bool {
    let Some(body) = signature.strip_prefix("-----BEGIN SSH SIGNATURE-----\n").and_then(|s| s.strip_suffix("-----END SSH SIGNATURE-----\n")) else { return false };
    let lines: Vec<&str> = body.strip_suffix('\n').map_or(Vec::new(), |b| b.split('\n').collect());
    signature.len() <= SIGNATURE_MOST && (1..=30).contains(&lines.len()) && lines.iter().all(|l| (1..=76).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')))
}

/// The allowed-signers file of `keys` for `namespace`, as ssh-keygen -Y verify reads it.
pub fn allowed_signers(namespace: &str, keys: &[String]) -> String {
    keys.iter().map(|k| { let mut p = k.split(' '); format!("{namespace} namespaces=\"{namespace}\" {} {}", p.next().unwrap_or(""), p.next().unwrap_or("")) }).collect::<Vec<_>>().join("\n")
}

/// Whether ssh-keygen's answer says a good signature of `namespace` with a key of `kind` (ED25519, ECDSA).
pub fn signature_said_good(said: &str, namespace: &str, kind: &str) -> bool {
    said.starts_with(&format!("Good \"{namespace}\" signature for {namespace} with {kind} key "))
}

/// A folder of the user's own, made new, that the brain's container refuses it by its name (profiles::BRAIN).
pub fn folder(at: &Path) -> Option<String> {
    let _ = std::fs::remove_dir_all(at);
    std::fs::DirBuilder::new().mode(0o700).create(at).ok()?;
    let is = std::fs::symlink_metadata(at).ok()?;
    let real = std::fs::canonicalize(at).ok()?.to_str()?.to_string();
    (is.is_dir() && is.uid() == sys::uid() && !real.contains(['"', '\\', '\n'])).then_some(real)
}

pub fn put(path: &str, bytes: &[u8]) -> bool {
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).is_ok_and(|mut to| to.write_all(bytes).is_ok())
}

/// Whether macOS's own ssh-keygen, in a container, says the signature of the manifest holds for one of `keys`. `work` is
/// made for it and taken away again.
pub fn held(work: &Path, manifest: &[u8], signature: &[u8], namespace: &str, kind: &str, keys: &[String]) -> bool {
    let said = (|| {
        if keys.is_empty() || !signature_form(std::str::from_utf8(signature).ok()?) {
            return None;
        }
        let real = folder(work)?;
        let file = |name: &str| format!("{real}/{name}");
        if !put(&file("manifest"), manifest) || !put(&file("manifest.sig"), signature) || !put(&file("allowed"), format!("{}\n", allowed_signers(namespace, keys)).as_bytes()) {
            return None;
        }
        let mut command: Vec<String> = ["/bin/sh", "-c", "exec \"$@\" <\"$0\"", &file("manifest")].map(String::from).to_vec();
        command.extend(contain::contain(VERIFIER, "/usr/bin/ssh-keygen", &[("WORK", &real)])?);
        command.extend(["-Y", "verify", "-f", &file("allowed"), "-I", namespace, "-n", namespace, "-s", &file("manifest.sig")].map(String::from));
        let words: Vec<&str> = command.iter().map(String::as_str).collect();
        let (said, well) = started::said(10.0, &started::Run::free(&words));
        Some(well && signature_said_good(&String::from_utf8_lossy(&said), namespace, kind))
    })();
    let _ = std::fs::remove_dir_all(work);
    said.unwrap_or(false)
}
