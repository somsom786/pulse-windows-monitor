use serde::Deserialize;
use std::{collections::BTreeMap, env, fs::File, io::BufReader, path::Path};

mod snapshot;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    root: Option<String>,
    scope: Option<String>,
    volume_total: Option<u64>,
    volume_free: Option<u64>,
    total_alloc: Option<u64>,
    errors: Option<u64>,
    cancelled: Option<bool>,
}

#[derive(Deserialize)]
struct Issue {
    path: String,
    code: u32,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Export {
    #[serde(default)]
    synthetic: bool,
    meta: Meta,
    #[serde(default)]
    errors: Vec<Issue>,
    skipped_links: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Index(Vec<Meta>),
    Detailed(Export),
}

fn amount(value: Option<i128>) -> String {
    match value {
        Some(n) => format!("{n} B ({:.2} TiB)", n as f64 / (1u64 << 40) as f64),
        None => "unknown".into(),
    }
}

fn report(data: Export, paths: bool) -> Result<String> {
    let m = data.meta;
    let scope = match m.root.as_deref() {
        Some(root)
            if root.len() == 3
                && root.as_bytes()[0].is_ascii_alphabetic()
                && matches!(&root.as_bytes()[1..], b":\\" | b":/") =>
        {
            "volume"
        }
        Some("") | None => m.scope.as_deref().unwrap_or("unknown"),
        _ => "folder or non-drive root",
    };
    let status = match m.cancelled {
        Some(false) => "finished",
        Some(true) => "cancelled",
        None => "completion unknown",
    };
    let used = match (m.volume_total, m.volume_free) {
        (Some(t), Some(f)) if f > t => return Err("free exceeds total".into()),
        (Some(t), Some(f)) if t > 0 => Some(i128::from(t - f)),
        _ => None,
    };
    let counted = m.total_alloc.map(i128::from);
    let gap = if scope == "volume" && m.cancelled == Some(false) {
        used.zip(counted).map(|(u, c)| u - c)
    } else {
        None
    };
    let label = if data.synthetic {
        "Synthetic"
    } else {
        "Saved scan"
    };
    let mut lines = vec![
        format!("{label} | {scope} | {status}"),
        format!("Windows used (total - free): {}", amount(used)),
        format!("PULSE allocated: {}", amount(counted)),
        format!("Unaccounted (used - allocated): {}", amount(gap)),
    ];
    if paths {
        if let Some(root) = m.root {
            lines.push(format!("Root: {root:?}"));
        }
    }
    let detailed = data.errors.len() as u64;
    let mut groups = BTreeMap::<String, Vec<String>>::new();
    for issue in data.errors {
        let reason = match issue.code {
            5 => "Access denied (5)".into(),
            32 => "In use (32)".into(),
            n => format!("Windows error {n}"),
        };
        groups.entry(reason).or_default().push(issue.path);
    }
    match m.errors {
        Some(n) if n < detailed => return Err("more error records than reported errors".into()),
        Some(n) if n > detailed => lines.push(format!("Errors without details: {}", n - detailed)),
        None => lines.push("Total errors: unknown".into()),
        Some(0) => lines.push("Recorded errors: 0".into()),
        _ => {}
    }
    match data.skipped_links {
        Some(names) => {
            groups.insert("Links not followed".into(), names);
        }
        None => lines.push("Links not followed: unknown".into()),
    }
    for (reason, locations) in groups {
        lines.push(format!("{reason}: {}", locations.len()));
        if paths {
            lines.extend(locations.into_iter().map(|name| format!("  {name:?}")));
        }
    }
    lines.push("Bytes missed at skipped or unreadable locations: unknown".into());
    Ok(lines.join("\n"))
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let file = args
        .next()
        .ok_or("expected a saved .json or .scan file [--paths]")?;
    let paths = match args.next() {
        Some(flag) if flag == "--paths" && args.next().is_none() => true,
        None => false,
        _ => return Err("expected only --paths after the input".into()),
    };
    let path = Path::new(&file);
    let input = BufReader::new(File::open(path)?);
    let exports = match path.extension().and_then(|s| s.to_str()) {
        Some("scan") => vec![snapshot::read(input, paths)?],
        Some("json") => match serde_json::from_reader(input)? {
            Input::Detailed(d) => vec![d],
            Input::Index(rows) => rows
                .into_iter()
                .map(|meta| Export {
                    meta,
                    ..Default::default()
                })
                .collect(),
        },
        _ => return Err("expected .json or .scan".into()),
    };
    if exports.is_empty() {
        return Err("empty scan index".into());
    }
    for (i, data) in exports.into_iter().enumerate() {
        println!("Scan {}\n{}", i + 1, report(data, paths)?);
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("scan-audit: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Export {
        serde_json::from_str(include_str!("../fixtures/synthetic.json")).unwrap()
    }

    #[test]
    fn denied_is_unknown_and_paths_are_opt_in() {
        let s = report(example(), false).unwrap();
        assert!(s.contains("Access denied (5): 2"));
        assert!(s.contains("In use (32): 1"));
        assert!(s.contains("Links not followed: 1"));
        assert!(s.contains("unreadable locations: unknown"));
        assert!(!s.contains("protected"));
        let detailed = report(example(), true).unwrap();
        assert!(detailed.contains("protected") && detailed.contains("archive-link"));
    }

    #[test]
    fn missing_counts_and_sizes_stay_unknown() {
        let d = serde_json::from_str(r#"{"meta":{"scope":"volume","cancelled":false}}"#).unwrap();
        let s = report(d, false).unwrap();
        for key in [
            "used (total - free)",
            "allocated",
            "(used - allocated)",
            "Total errors",
            "Links not followed",
        ] {
            assert!(s.contains(&format!("{key}: unknown")));
        }
    }

    #[test]
    fn binary_units_and_exact_signed_difference() {
        assert_eq!(amount(Some(1 << 40)), "1099511627776 B (1.00 TiB)");
        assert_eq!(
            amount(Some(1_000_000_000_000)),
            "1000000000000 B (0.91 TiB)"
        );
        let mut d = example();
        d.meta.total_alloc = Some(1_649_267_441_665);
        assert!(report(d, false)
            .unwrap()
            .contains("(used - allocated): -1 B"));
    }

    #[test]
    fn partial_scans_do_not_get_a_volume_gap() {
        let mut d = example();
        d.meta.root = Some("folder".into());
        assert!(report(d, false)
            .unwrap()
            .contains("(used - allocated): unknown"));
        let mut d = example();
        d.meta.cancelled = Some(true);
        assert!(report(d, false)
            .unwrap()
            .contains("(used - allocated): unknown"));
    }

    #[test]
    fn index_cannot_supply_reasons() {
        let Input::Index(mut rows) =
            serde_json::from_str(r#"[{"errors":7,"volumeTotal":0,"volumeFree":0}]"#).unwrap()
        else {
            panic!()
        };
        let s = report(
            Export {
                meta: rows.remove(0),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        assert!(s.contains("Errors without details: 7"));
        assert!(s.contains("Windows used (total - free): unknown"));
        assert!(!s.contains("Access denied"));
    }

    #[test]
    fn rejects_inconsistent_exports() {
        let mut d = example();
        d.meta.volume_free = Some(u64::MAX);
        assert!(report(d, false).is_err());
        let mut d = example();
        d.meta.errors = Some(2);
        assert!(report(d, false).is_err());
        assert!(snapshot::read(&b"bad snapshot"[..], false).is_err());
    }

    #[test]
    fn native_snapshot_preserves_error_and_link_details() {
        use lz4_flex::frame::FrameEncoder;
        let mut out = FrameEncoder::new(Vec::new());
        let header = (
            "id", "root", 0u64, 0u64, 0u64, 0u64, 90u64, 80u64, 2u64, 200u64, 100u64, 0u64, 0u64,
            false, "NTFS",
        );
        let node = |off: u32, flags: u8| {
            (
                0u32, 0u32, 0u32, off, 4u16, flags, 0u8, 0u64, 0u64, 0u32, 0u32, 0u64,
            )
        };
        let tree = (
            header,
            vec![node(0, 1), node(4, 3)],
            b"rootlink".as_slice(),
            vec![("locked", 5u32)],
        );
        bincode::serialize_into(&mut out, &tree).unwrap();
        let bytes = out.finish().unwrap();
        let s = report(snapshot::read(bytes.as_slice(), true).unwrap(), true).unwrap();
        for text in [
            "80 B",
            "Links not followed: 1",
            "link",
            "locked",
            "Errors without details: 1",
        ] {
            assert!(s.contains(text));
        }
    }
}
