//! The VIrage runs in bench\: each folder's run.json, read into what the
//! Benchmark page shows and compares.

use std::path::Path;

pub struct Pass {
    pub part: String,
    pub status: String,
    pub fps: Option<f64>,
    pub p99_ms: Option<f64>,
}

pub struct Run {
    /// The folder's name: the run's start time and an id.
    pub name: String,
    pub status: String,
    pub failure: Option<String>,
    pub exe_sha: String,
    pub fps: Option<f64>,
    pub passes: Vec<Pass>,
}

fn text(v: &serde_json::Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_owned()
}

fn num(v: &serde_json::Value, key: &str) -> Option<f64> {
    v.get(key).and_then(serde_json::Value::as_f64)
}

pub fn parse(folder: &Path, json: &str) -> Option<Run> {
    let d: serde_json::Value = serde_json::from_str(json).ok()?;
    let passes = d
        .get("passes")
        .and_then(|p| p.as_array())
        .map(|ps| {
            ps.iter()
                .map(|p| {
                    let s = p.get("summary").cloned().unwrap_or(serde_json::Value::Null);
                    Pass {
                        part: text(p, "part"),
                        status: text(p, "status"),
                        fps: num(&s, "fps_mean"),
                        p99_ms: num(&s, "frametime_p99_ms"),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let failure = d.get("failure").filter(|f| !f.is_null()).map(|f| {
        let code = text(f, "code");
        let event = text(f, "event");
        if event.is_empty() { code } else { format!("{code}: {event}") }
    });
    let summary = d.get("summary").cloned().unwrap_or(serde_json::Value::Null);
    Some(Run {
        name: folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        status: text(&d, "status"),
        failure,
        exe_sha: d.get("build").map(|b| text(b, "executable_sha256")).unwrap_or_default(),
        fps: num(&summary, "fps_mean"),
        passes,
    })
}

/// The runs in `bench`, newest first; folders with no readable run.json are left out.
pub fn list(bench: &Path) -> Vec<Run> {
    let Ok(entries) = std::fs::read_dir(bench) else { return Vec::new() };
    let mut runs: Vec<Run> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let json = std::fs::read_to_string(e.path().join("run.json")).ok()?;
            parse(&e.path(), &json)
        })
        .collect();
    runs.sort_by(|a, b| b.name.cmp(&a.name));
    runs
}

/// A run's start in words, on the player's clock: `20261218T205918Z-a725705c` as `18/12 às 17:59`.
pub fn when(name: &str, offset: i64, today: i64) -> String {
    let b = name.as_bytes();
    if b.len() >= 15 && b[8] == b'T' && b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit) {
        let n = |at: usize| &name[at..at + 2];
        crate::session::when(&format!("{}-{}-{}T{}:{}:{}", &name[..4], n(4), n(6), n(9), n(11), n(13)), offset, today)
    } else {
        name.to_owned()
    }
}

/// The track's passes in Portuguese.
pub fn part_name(part: &str) -> &str {
    match part {
        "abismo-key-road" => "Estrada do Abismo (Keys)",
        "vice-city-downtown-1" => "Centro de Vice City",
        "atlantic-coast" => "Costa do Atlântico",
        "port-gellhorn-road" => "Estrada de Port Gellhorn",
        "jason-house" => "Casa do Jason",
        "fast-drive" => "Fast-drive (220 km/h)",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_run() {
        let json = r#"{"status":"failed","failure":{"code":"scenario_error","event":"camera_not_on_route","pass":6},
            "build":{"executable_sha256":"8224"},"summary":{"fps_mean":26.4},
            "passes":[{"part":"vice-city-downtown-1","status":"complete","summary":{"fps_mean":22.3,"frametime_p99_ms":69.7}},
                      {"part":"fast-drive","status":"failed","summary":null}]}"#;
        let run = parse(Path::new("bench/20261218T205918Z-a725705c"), json).unwrap();
        assert_eq!(run.failure.as_deref(), Some("scenario_error: camera_not_on_route"));
        assert_eq!(run.passes[0].fps, Some(22.3));
        assert_eq!(run.passes[1].fps, None);
        assert_eq!(when(&run.name, -180, crate::manage::days(2026, 12, 26)), "18/12 às 17:59");
        assert_eq!(when("minha pasta de teste", -180, 0), "minha pasta de teste");
    }
}
