//! Mod pack loading, JSON span tracking, source license validation and
//! scenario/localization verification with exact `file:line:col` diagnostics.
//! Completely independent of rendering.
use crate::{
    diplomacy::{RawTheater, Theater},
    locale::{Locale, LocaleCatalog},
    world::{Country, ProvinceId, Terrain, World},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

const EMBEDDED_LICENSES_JSON: &str = include_str!("../assets/licenses.json");

const ALLOWED_SPDX: &[&str] = &[
    "GPL-3.0-or-later",
    "GPL-3.0-only",
    "GPL-3.0",
    "SIL-OFL-1.1",
    "OFL-1.1",
    "CC0-1.0",
    "CC-BY-4.0",
    "CC-BY-SA-4.0",
    "MIT",
    "Apache-2.0",
    "Zlib",
    "0BSD",
    "Unlicense",
    "ISC",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "Unicode-3.0",
    "Public-Domain",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error => f.write_str("error"),
            Self::Warning => f.write_str("warning"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub json_path: String,
    pub code: String,
    pub severity: Severity,
    pub message: String,
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path_part = if self.json_path.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.json_path)
        };
        write!(
            f,
            "{}:{}:{}: {} [{}]{}: {}",
            self.file, self.line, self.column, self.severity, self.code, path_part, self.message
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ValidationReport {
    pub issues: Vec<ValidationIssue>,
    pub checks_passed: usize,
}

impl ValidationReport {
    pub fn has_errors(&self) -> bool {
        self.issues.iter().any(|i| i.severity == Severity::Error)
    }

    pub fn push_error(
        &mut self,
        file: impl Into<String>,
        line: usize,
        column: usize,
        json_path: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.issues.push(ValidationIssue {
            file: file.into(),
            line: line.max(1),
            column: column.max(1),
            json_path: json_path.into(),
            code: code.into(),
            severity: Severity::Error,
            message: message.into(),
        });
    }

    pub fn merge(&mut self, other: ValidationReport) {
        self.issues.extend(other.issues);
        self.checks_passed += other.checks_passed;
    }
}

impl fmt::Display for ValidationReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (idx, issue) in self.issues.iter().enumerate() {
            if idx > 0 {
                writeln!(f)?;
            }
            write!(f, "{issue}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LicenseEntry {
    pub id: String,
    pub name: String,
    pub path: String,
    pub source: String,
    pub spdx: String,
    pub license_file: String,
    pub copyright: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LicenseManifest {
    pub entries: Vec<LicenseEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub license: String,
    #[serde(default)]
    pub description: String,
    pub scenario: String,
    #[serde(default)]
    pub locales: BTreeMap<String, String>,
    pub licenses_file: String,
}

#[derive(Clone, Debug)]
pub struct LoadedMod {
    pub dir: PathBuf,
    pub manifest: ModManifest,
    pub theater: Theater,
    pub locales: BTreeMap<String, LocaleCatalog>,
    pub licenses: LicenseManifest,
}

pub fn embedded_licenses() -> Result<LicenseManifest, String> {
    serde_json::from_str(EMBEDDED_LICENSES_JSON).map_err(|e| e.to_string())
}

/// Lightweight JSON byte-offset -> `(line, column)` pointer indexer.
/// Records exact 1-indexed start positions for every JSON Pointer path (`""`,
/// `"/provinces/2/id"`, `"/strings/bar.save"`, etc.) with zero extra crates.
struct JsonSpans {
    positions: BTreeMap<String, (usize, usize)>,
}

impl JsonSpans {
    fn parse(text: &str) -> Self {
        let mut p = SpanParser {
            bytes: text.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
            positions: BTreeMap::new(),
        };
        p.skip_ws();
        p.parse_value("");
        Self {
            positions: p.positions,
        }
    }

    fn locate(&self, path: &str) -> (usize, usize) {
        if let Some(&loc) = self.positions.get(path) {
            return loc;
        }
        let mut cur = path;
        while let Some(pos) = cur.rfind('/') {
            cur = &cur[..pos];
            if let Some(&loc) = self.positions.get(cur) {
                return loc;
            }
        }
        self.positions.get("").copied().unwrap_or((1, 1))
    }
}

struct SpanParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
    positions: BTreeMap<String, (usize, usize)>,
}

impl<'a> SpanParser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.pos)?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn parse_string_value(&mut self) -> Option<String> {
        if self.peek() != Some(b'"') {
            return None;
        }
        self.bump();
        let mut out = Vec::new();
        while let Some(b) = self.bump() {
            if b == b'"' {
                return String::from_utf8(out).ok();
            }
            if b == b'\\' {
                if let Some(esc) = self.bump() {
                    match esc {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let mut hex = [0u8; 4];
                            for slot in &mut hex {
                                *slot = self.bump()?;
                            }
                            if let Ok(s) = std::str::from_utf8(&hex)
                                && let Ok(code) = u32::from_str_radix(s, 16)
                                && let Some(ch) = char::from_u32(code)
                            {
                                let mut buf = [0u8; 4];
                                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                            }
                        }
                        other => out.push(other),
                    }
                }
            } else {
                out.push(b);
            }
        }
        None
    }

    fn parse_value(&mut self, path: &str) {
        self.skip_ws();
        let loc = (self.line, self.col);
        self.positions.insert(path.to_owned(), loc);
        match self.peek() {
            Some(b'{') => {
                self.bump();
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.bump();
                    return;
                }
                loop {
                    self.skip_ws();
                    let Some(key) = self.parse_string_value() else {
                        break;
                    };
                    self.skip_ws();
                    if self.peek() == Some(b':') {
                        self.bump();
                    }
                    let escaped = key.replace('~', "~0").replace('/', "~1");
                    let child = format!("{path}/{escaped}");
                    self.parse_value(&child);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.bump();
                        }
                        Some(b'}') => {
                            self.bump();
                            break;
                        }
                        _ => break,
                    }
                }
            }
            Some(b'[') => {
                self.bump();
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.bump();
                    return;
                }
                let mut idx = 0usize;
                loop {
                    let child = format!("{path}/{idx}");
                    self.parse_value(&child);
                    idx += 1;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => {
                            self.bump();
                        }
                        Some(b']') => {
                            self.bump();
                            break;
                        }
                        _ => break,
                    }
                }
            }
            Some(b'"') => {
                let _ = self.parse_string_value();
            }
            Some(_) => {
                while let Some(b) = self.peek() {
                    if matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                        break;
                    }
                    self.bump();
                }
            }
            None => {}
        }
    }
}

fn is_safe_relative(rel: &str) -> bool {
    if rel.trim().is_empty() || rel.contains('\\') {
        return false;
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return false;
    }
    path.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn spdx_allowed(expr: &str) -> bool {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed
        .split(" OR ")
        .all(|part| ALLOWED_SPDX.contains(&part.trim()))
}

pub fn validate_theater_str(file: &str, text: &str) -> Result<Theater, ValidationReport> {
    let mut report = ValidationReport::default();
    let raw: RawTheater = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(err) => {
            report.push_error(
                file,
                err.line(),
                err.column(),
                "",
                "JSON_SCHEMA",
                err.to_string(),
            );
            return Err(report);
        }
    };
    let spans = JsonSpans::parse(text);
    match Theater::validate_raw_all(raw) {
        Ok(theater) => Ok(theater),
        Err(errs) => {
            for (json_path, code, msg) in errs {
                let (line, col) = spans.locate(&json_path);
                report.push_error(file, line, col, json_path, code, msg);
            }
            Err(report)
        }
    }
}

pub fn validate_theater_file(path: &Path) -> Result<Theater, ValidationReport> {
    let label = path.to_string_lossy().into_owned();
    let text = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            let mut report = ValidationReport::default();
            report.push_error(&label, 1, 1, "", "IO_READ", err.to_string());
            return Err(report);
        }
    };
    validate_theater_str(&label, &text)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorldProvince {
    id: ProvinceId,
    name: String,
    center: [u32; 2],
    #[allow(dead_code)]
    terrain: Terrain,
    #[allow(dead_code)]
    owner: Country,
    #[allow(dead_code)]
    controller: Option<Country>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorldScenario {
    depot: ProvinceId,
    objective: ProvinceId,
    provinces: Vec<RawWorldProvince>,
    links: Vec<[ProvinceId; 2]>,
}

pub fn validate_world_str(file: &str, text: &str) -> Result<World, ValidationReport> {
    let mut report = ValidationReport::default();
    let raw: RawWorldScenario = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(err) => {
            report.push_error(
                file,
                err.line(),
                err.column(),
                "",
                "JSON_SCHEMA",
                err.to_string(),
            );
            return Err(report);
        }
    };
    let spans = JsonSpans::parse(text);
    let mut seen_ids = BTreeSet::new();
    let mut seen_centers = BTreeSet::new();
    for (idx, p) in raw.provinces.iter().enumerate() {
        if !seen_ids.insert(p.id) {
            let (l, c) = spans.locate(&format!("/provinces/{idx}/id"));
            report.push_error(
                file,
                l,
                c,
                format!("/provinces/{idx}/id"),
                "PROV_DUP_ID",
                format!("duplicate province ID {}", p.id.0),
            );
        }
        if p.name.trim().is_empty() {
            let (l, c) = spans.locate(&format!("/provinces/{idx}/name"));
            report.push_error(
                file,
                l,
                c,
                format!("/provinces/{idx}/name"),
                "PROV_EMPTY_NAME",
                format!("province {} has no name", p.id.0),
            );
        }
        if !seen_centers.insert(p.center) {
            let (l, c) = spans.locate(&format!("/provinces/{idx}/center"));
            report.push_error(
                file,
                l,
                c,
                format!("/provinces/{idx}/center"),
                "PROV_DUP_CENTER",
                format!("duplicate map center for province {}", p.id.0),
            );
        }
    }
    if !seen_ids.contains(&raw.depot) {
        let (l, c) = spans.locate("/depot");
        report.push_error(
            file,
            l,
            c,
            "/depot",
            "WORLD_DEPOT",
            format!("unknown province {}", raw.depot.0),
        );
    }
    if !seen_ids.contains(&raw.objective) {
        let (l, c) = spans.locate("/objective");
        report.push_error(
            file,
            l,
            c,
            "/objective",
            "WORLD_OBJECTIVE",
            format!("unknown province {}", raw.objective.0),
        );
    }
    if raw.depot == raw.objective {
        let (l, c) = spans.locate("/objective");
        report.push_error(
            file,
            l,
            c,
            "/objective",
            "WORLD_DISTINCT",
            "depot and objective must be distinct",
        );
    }
    let mut adj: BTreeMap<ProvinceId, Vec<ProvinceId>> = BTreeMap::new();
    let mut seen_links = BTreeSet::new();
    for (idx, &[a, b]) in raw.links.iter().enumerate() {
        let path = format!("/links/{idx}");
        if a == b {
            let (l, c) = spans.locate(&path);
            report.push_error(
                file,
                l,
                c,
                path,
                "LINK_SELF",
                format!("self-link at province {}", a.0),
            );
            continue;
        }
        if !seen_ids.contains(&a) {
            let lp = format!("/links/{idx}/0");
            let (l, c) = spans.locate(&lp);
            report.push_error(
                file,
                l,
                c,
                lp,
                "LINK_UNKNOWN",
                format!("unknown province {}", a.0),
            );
            continue;
        }
        if !seen_ids.contains(&b) {
            let lp = format!("/links/{idx}/1");
            let (l, c) = spans.locate(&lp);
            report.push_error(
                file,
                l,
                c,
                lp,
                "LINK_UNKNOWN",
                format!("unknown province {}", b.0),
            );
            continue;
        }
        let pair = if a <= b { (a, b) } else { (b, a) };
        if !seen_links.insert(pair) {
            let (l, c) = spans.locate(&path);
            report.push_error(
                file,
                l,
                c,
                path,
                "LINK_DUP",
                format!("duplicate link {} - {}", pair.0.0, pair.1.0),
            );
            continue;
        }
        adj.entry(a).or_default().push(b);
        adj.entry(b).or_default().push(a);
    }
    if seen_ids.contains(&raw.depot) && seen_ids.contains(&raw.objective) {
        let mut visited = BTreeSet::from([raw.depot]);
        let mut stack = vec![raw.depot];
        while let Some(cur) = stack.pop() {
            if let Some(nbrs) = adj.get(&cur) {
                for &n in nbrs {
                    if visited.insert(n) {
                        stack.push(n);
                    }
                }
            }
        }
        if !visited.contains(&raw.objective) {
            let (l, c) = spans.locate("/objective");
            report.push_error(
                file,
                l,
                c,
                "/objective",
                "WORLD_UNREACHABLE",
                format!(
                    "unreachable objective {} from depot {}",
                    raw.objective.0, raw.depot.0
                ),
            );
        }
    }
    if report.has_errors() {
        return Err(report);
    }
    World::from_json(text).map_err(|msg| {
        report.push_error(file, 1, 1, "", "WORLD_INVALID", msg);
        report
    })
}

pub fn validate_world_file(path: &Path) -> Result<World, ValidationReport> {
    let label = path.to_string_lossy().into_owned();
    let text = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            let mut report = ValidationReport::default();
            report.push_error(&label, 1, 1, "", "IO_READ", err.to_string());
            return Err(report);
        }
    };
    validate_world_str(&label, &text)
}

pub fn validate_locale_str(
    file: &str,
    text: &str,
    reference: &Locale,
    require_all_keys: bool,
) -> Result<LocaleCatalog, ValidationReport> {
    let mut report = ValidationReport::default();
    let catalog: LocaleCatalog = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(err) => {
            report.push_error(
                file,
                err.line(),
                err.column(),
                "",
                "JSON_SCHEMA",
                err.to_string(),
            );
            return Err(report);
        }
    };
    let spans = JsonSpans::parse(text);
    if catalog.code.trim().is_empty() {
        let (l, c) = spans.locate("/code");
        report.push_error(
            file,
            l,
            c,
            "/code",
            "LOCALE_CODE",
            "locale code cannot be empty",
        );
    }
    if catalog.name.trim().is_empty() {
        let (l, c) = spans.locate("/name");
        report.push_error(
            file,
            l,
            c,
            "/name",
            "LOCALE_NAME",
            "locale name cannot be empty",
        );
    }
    let ref_keys = reference.keys();
    for (key, value) in &catalog.strings {
        let escaped = key.replace('~', "~0").replace('/', "~1");
        let path = format!("/strings/{escaped}");
        if value.trim().is_empty() {
            let (l, c) = spans.locate(&path);
            report.push_error(
                file,
                l,
                c,
                path,
                "LOCALE_EMPTY",
                format!("translation for '{key}' cannot be empty"),
            );
            continue;
        }
        if ref_keys.contains(key.as_str()) {
            let expected = Locale::placeholders(reference.tr(key));
            let actual = Locale::placeholders(value);
            if expected != actual {
                let (l, c) = spans.locate(&path);
                report.push_error(
                    file,
                    l,
                    c,
                    path,
                    "LOCALE_PLACEHOLDER",
                    format!(
                        "placeholder mismatch for '{key}': expected {:?}, got {:?}",
                        expected, actual
                    ),
                );
            }
        }
    }
    if require_all_keys {
        for key in ref_keys {
            if !catalog.strings.contains_key(key) {
                let (l, c) = spans.locate("/strings");
                report.push_error(
                    file,
                    l,
                    c,
                    "/strings",
                    "LOCALE_MISSING_KEY",
                    format!("missing required translation key '{key}'"),
                );
            }
        }
    }
    if report.has_errors() {
        Err(report)
    } else {
        Ok(catalog)
    }
}

pub fn validate_locale_file(
    path: &Path,
    reference: &Locale,
    require_all_keys: bool,
) -> Result<LocaleCatalog, ValidationReport> {
    let label = path.to_string_lossy().into_owned();
    let text = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            let mut report = ValidationReport::default();
            report.push_error(&label, 1, 1, "", "IO_READ", err.to_string());
            return Err(report);
        }
    };
    validate_locale_str(&label, &text, reference, require_all_keys)
}

fn normalize_rel(root: &Path, full: &Path) -> Option<String> {
    let rel = full.strip_prefix(root).ok()?;
    Some(
        rel.components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/"),
    )
}

pub fn validate_licenses_file(
    root: &Path,
    manifest_path: &Path,
    tracked_dirs: &[&str],
) -> Result<LicenseManifest, ValidationReport> {
    let label = manifest_path.to_string_lossy().into_owned();
    let mut report = ValidationReport::default();
    let text = match fs::read_to_string(manifest_path) {
        Ok(s) => s,
        Err(err) => {
            report.push_error(&label, 1, 1, "", "IO_READ", err.to_string());
            return Err(report);
        }
    };
    let manifest: LicenseManifest = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(err) => {
            report.push_error(
                &label,
                err.line(),
                err.column(),
                "",
                "JSON_SCHEMA",
                err.to_string(),
            );
            return Err(report);
        }
    };
    let spans = JsonSpans::parse(&text);
    let mut seen_ids = BTreeSet::new();
    let mut tracked_paths = BTreeSet::new();
    for (idx, entry) in manifest.entries.iter().enumerate() {
        let base = format!("/entries/{idx}");
        if entry.id.trim().is_empty() || !seen_ids.insert(entry.id.as_str()) {
            let jp = format!("{base}/id");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_ID",
                format!("empty or duplicate license entry id '{}'", entry.id),
            );
        }
        if entry.name.trim().is_empty() {
            let jp = format!("{base}/name");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_NAME",
                "asset name cannot be empty",
            );
        }
        if entry.source.trim().is_empty() {
            let jp = format!("{base}/source");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_SOURCE",
                "asset source provenance cannot be empty",
            );
        }
        if entry.copyright.trim().is_empty() {
            let jp = format!("{base}/copyright");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_COPYRIGHT",
                "copyright holder cannot be empty",
            );
        }
        if !spdx_allowed(&entry.spdx) {
            let jp = format!("{base}/spdx");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_SPDX",
                format!(
                    "disallowed or GPL-incompatible SPDX identifier '{}'",
                    entry.spdx
                ),
            );
        }
        if !is_safe_relative(&entry.path) {
            let jp = format!("{base}/path");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_PATH",
                format!("invalid relative asset path '{}'", entry.path),
            );
        } else {
            let full = root.join(&entry.path);
            if !full.is_file() {
                let jp = format!("{base}/path");
                let (l, c) = spans.locate(&jp);
                report.push_error(
                    &label,
                    l,
                    c,
                    jp,
                    "LICENSE_ASSET_MISSING",
                    format!("tracked asset file does not exist: '{}'", entry.path),
                );
            } else {
                tracked_paths.insert(entry.path.clone());
            }
        }
        if !is_safe_relative(&entry.license_file) {
            let jp = format!("{base}/license_file");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_FILE_PATH",
                format!(
                    "invalid relative license file path '{}'",
                    entry.license_file
                ),
            );
        } else if !root.join(&entry.license_file).is_file() {
            let jp = format!("{base}/license_file");
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &label,
                l,
                c,
                jp,
                "LICENSE_FILE_MISSING",
                format!("license file does not exist: '{}'", entry.license_file),
            );
        }
    }

    for dir_rel in tracked_dirs {
        let dir_path = root.join(dir_rel);
        if let Ok(entries) = fs::read_dir(&dir_path) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.is_file()
                    && let Some(rel) = normalize_rel(root, &p)
                    && !tracked_paths.contains(&rel)
                {
                    let (l, c) = spans.locate("/entries");
                    report.push_error(
                        &label,
                        l,
                        c,
                        "/entries",
                        "LICENSE_UNTRACKED",
                        format!("file '{rel}' is missing from license manifest"),
                    );
                }
            }
        }
    }

    if report.has_errors() {
        Err(report)
    } else {
        Ok(manifest)
    }
}

pub fn validate_workspace_licenses(root: &Path) -> Result<LicenseManifest, ValidationReport> {
    validate_licenses_file(
        root,
        &root.join("assets/licenses.json"),
        &["scenarios", "assets/fonts", "assets/locales"],
    )
}

pub fn load_mod_pack(dir: &Path) -> Result<LoadedMod, ValidationReport> {
    let mut report = ValidationReport::default();
    let manifest_path = dir.join("mod.json");
    let manifest_label = manifest_path.to_string_lossy().into_owned();
    let manifest_text = match fs::read_to_string(&manifest_path) {
        Ok(s) => s,
        Err(err) => {
            report.push_error(
                &manifest_label,
                1,
                1,
                "",
                "MOD_MANIFEST_IO",
                err.to_string(),
            );
            return Err(report);
        }
    };
    let manifest: ModManifest = match serde_json::from_str(&manifest_text) {
        Ok(v) => v,
        Err(err) => {
            report.push_error(
                &manifest_label,
                err.line(),
                err.column(),
                "",
                "JSON_SCHEMA",
                err.to_string(),
            );
            return Err(report);
        }
    };
    let spans = JsonSpans::parse(&manifest_text);
    if manifest.id.trim().is_empty()
        || !manifest
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        let (l, c) = spans.locate("/id");
        report.push_error(
            &manifest_label,
            l,
            c,
            "/id",
            "MOD_ID",
            "mod id must be non-empty ASCII alphanumeric, '_' or '-'",
        );
    }
    if manifest.name.trim().is_empty() {
        let (l, c) = spans.locate("/name");
        report.push_error(
            &manifest_label,
            l,
            c,
            "/name",
            "MOD_NAME",
            "mod name cannot be empty",
        );
    }
    if !spdx_allowed(&manifest.license) {
        let (l, c) = spans.locate("/license");
        report.push_error(
            &manifest_label,
            l,
            c,
            "/license",
            "MOD_LICENSE",
            format!(
                "disallowed or GPL-incompatible mod license '{}'",
                manifest.license
            ),
        );
    }

    let mut theater_opt = None;
    if !is_safe_relative(&manifest.scenario) {
        let (l, c) = spans.locate("/scenario");
        report.push_error(
            &manifest_label,
            l,
            c,
            "/scenario",
            "MOD_PATH",
            format!("unsafe or absolute scenario path '{}'", manifest.scenario),
        );
    } else {
        match validate_theater_file(&dir.join(&manifest.scenario)) {
            Ok(t) => theater_opt = Some(t),
            Err(r) => report.merge(r),
        }
    }

    let en = match Locale::builtin("en") {
        Ok(l) => l,
        Err(e) => {
            report.push_error("assets/locales/en.json", 1, 1, "", "LOCALE_BUILTIN", e);
            return Err(report);
        }
    };
    let mut locales = BTreeMap::new();
    for (code, rel_path) in &manifest.locales {
        let jp = format!("/locales/{code}");
        if !is_safe_relative(rel_path) {
            let (l, c) = spans.locate(&jp);
            report.push_error(
                &manifest_label,
                l,
                c,
                jp,
                "MOD_PATH",
                format!("unsafe or absolute locale path '{rel_path}'"),
            );
            continue;
        }
        match validate_locale_file(&dir.join(rel_path), &en, false) {
            Ok(cat) => {
                locales.insert(code.clone(), cat);
            }
            Err(r) => report.merge(r),
        }
    }

    let mut licenses_opt = None;
    if !is_safe_relative(&manifest.licenses_file) {
        let (l, c) = spans.locate("/licenses_file");
        report.push_error(
            &manifest_label,
            l,
            c,
            "/licenses_file",
            "MOD_PATH",
            format!(
                "unsafe or absolute licenses_file path '{}'",
                manifest.licenses_file
            ),
        );
    } else {
        match validate_licenses_file(dir, &dir.join(&manifest.licenses_file), &[]) {
            Ok(m) => licenses_opt = Some(m),
            Err(r) => report.merge(r),
        }
    }

    if report.has_errors() {
        return Err(report);
    }
    Ok(LoadedMod {
        dir: dir.to_path_buf(),
        manifest,
        theater: theater_opt.expect("validated theater"),
        locales,
        licenses: licenses_opt.expect("validated licenses"),
    })
}

pub fn validate_mod_dir(dir: &Path) -> Result<LoadedMod, ValidationReport> {
    load_mod_pack(dir)
}

/// Validate all built-in scenarios, locales, license manifest, and the example mod pack.
pub fn validate_workspace_all(root: &Path) -> ValidationReport {
    let mut report = ValidationReport::default();

    let kestrel = root.join("scenarios/kestrel.json");
    match validate_world_file(&kestrel) {
        Ok(_) => report.checks_passed += 1,
        Err(r) => report.merge(r),
    }

    for name in [
        "scenarios/three_valleys.json",
        "scenarios/skerry_strait.json",
        "scenarios/narvik_1940.json",
        "scenarios/low_countries_1940.json",
    ] {
        match validate_theater_file(&root.join(name)) {
            Ok(_) => report.checks_passed += 1,
            Err(r) => report.merge(r),
        }
    }

    match Locale::builtin("en") {
        Ok(en) => {
            report.checks_passed += 1;
            match validate_locale_file(&root.join("assets/locales/es.json"), &en, true) {
                Ok(_) => report.checks_passed += 1,
                Err(r) => report.merge(r),
            }
        }
        Err(e) => report.push_error("assets/locales/en.json", 1, 1, "", "LOCALE_BUILTIN", e),
    }

    match validate_workspace_licenses(root) {
        Ok(_) => report.checks_passed += 1,
        Err(r) => report.merge(r),
    }

    let example_mod = root.join("mods/example_baltic_1939");
    if example_mod.is_dir() {
        match load_mod_pack(&example_mod) {
            Ok(_) => report.checks_passed += 1,
            Err(r) => report.merge(r),
        }
    }

    report
}
