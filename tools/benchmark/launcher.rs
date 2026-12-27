//! Standalone console launcher. The game writes one result per process.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const BUILD: &str = "powered-v3";
const STAGES: [(&str, u64); 6] = [
    ("valley", 30),
    ("workshop", 30),
    ("50", 30),
    ("250", 45),
    ("1000", 45),
    ("5000", 30),
];

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::{io::AsRawHandle, process::CommandExt};

    // SYSTEMTIME and PROCESS_MEMORY_COUNTERS from the Windows SDK.
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        faults: u32,
        peak_working_set: usize,
        remaining: [usize; 7],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
        fn K32GetProcessMemoryInfo(
            handle: *mut std::ffi::c_void,
            counters: *mut Counters,
            size: u32,
        ) -> i32;
    }

    pub fn timestamp() -> String {
        let mut t = [0; 8];
        // SAFETY: t has all eight writable WORD fields of SYSTEMTIME.
        unsafe { GetLocalTime(&mut t) };
        let [y, m, _, d, h, min, s, _] = t;
        format!("{y:04}-{m:02}-{d:02}_{h:02}-{min:02}-{s:02}")
    }

    pub fn peak(child: &Child) -> Option<usize> {
        let size = size_of::<Counters>() as u32;
        let mut c = Counters {
            size,
            ..Default::default()
        };
        // SAFETY: child owns the live handle and c is writable for size bytes.
        let ok = unsafe { K32GetProcessMemoryInfo(child.as_raw_handle(), &mut c, size) };
        (ok != 0).then_some(c.peak_working_set)
    }

    pub fn hardware() -> Option<Value> {
        let ps = PathBuf::from(env::var_os("SystemRoot")?)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let query = r#"
            $ErrorActionPreference='Stop'
            [Console]::OutputEncoding=[Text.Encoding]::UTF8
            $cpu=Get-CimInstance Win32_Processor | Select-Object -First 1
            $os=Get-CimInstance Win32_OperatingSystem
            $gpu=@(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name })
            @{run_id=[guid]::NewGuid().ToString("N");cpu=$cpu.Name.Trim(); graphics_adapters=$gpu; ram_gib=[math]::Round($os.TotalVisibleMemorySize/1MB,1); windows_build=$os.BuildNumber} | ConvertTo-Json -Compress
        "#;
        let mut child = Command::new(ps)
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", query])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return None,
                Ok(None) if start.elapsed() < Duration::from_secs(6) => {
                    thread::sleep(Duration::from_millis(100))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
        serde_json::from_slice(&child.wait_with_output().ok()?.stdout).ok()
    }
}

#[cfg(not(windows))]
mod windows {
    use super::*;
    pub fn timestamp() -> String {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .to_string()
    }
    pub fn hardware() -> Option<Value> {
        None
    }
    pub fn peak(_: &Child) -> Option<usize> {
        None
    }
}

fn answer(prompt: &str, choices: &[&str]) -> io::Result<String> {
    loop {
        print!("{prompt} ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Ok("q".into());
        }
        let key = line.trim().to_ascii_lowercase();
        if key == "q" || choices.contains(&key.as_str()) {
            return Ok(key);
        }
        println!("Enter one of the listed choices, or Q to quit.");
    }
}

fn result_dir(root: &Path, stamp: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(root)?;
    for i in 0..1000 {
        let path = root.join(format!("{stamp}-{i:03}"));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn validate(raw: &Value, stage: &str, duration: u64) -> Option<Value> {
    if raw["stage"] != stage
        || raw["height"].as_u64()? == 0
        || raw["width"].as_u64()? == 0
        || !raw["verified"].is_boolean()
        || raw["seconds"].as_f64()? < duration as f64 - 0.1
    {
        return None;
    }
    let mut clean = json!({"stage":stage,"verified":raw["verified"]});
    for key in [
        "width",
        "height",
        "warmup_seconds",
        "seconds",
        "active_machines",
        "units",
        "engine_fps",
        "low_1_fps",
        "worst_ms",
        "steps_per_second",
    ] {
        let value = raw.get(key)?;
        if !(stage == "valley" && key == "steps_per_second" && value.is_null())
            && value.as_f64()? < 0.0
        {
            return None;
        }
        clean[key] = value.clone();
    }
    if let Some(n) = raw["ticks"].as_u64() {
        clean["ticks"] = json!(n);
    }
    if let Some(unit @ ("coils" | "ingots" | "none")) = raw["unit_name"].as_str() {
        clean["unit_name"] = json!(unit);
    }
    if raw["verified"] == true {
        let ticks = duration * 20;
        let expected = match stage {
            "valley" => (0, 0, 0, "none"),
            "workshop" => (3, ticks, 6, "ingots"),
            _ => {
                let count = stage.parse::<u64>().ok()?;
                (count, ticks, count / 5 * ((ticks + 110) / 200), "coils")
            }
        };
        if (
            raw["active_machines"].as_u64()?,
            raw["ticks"].as_u64()?,
            raw["units"].as_u64()?,
            raw["unit_name"].as_str()?,
        ) != expected
            || raw["engine_fps"].as_f64()? <= 0.0
            || raw["low_1_fps"].as_f64()? <= 0.0
        {
            return None;
        }
    }
    Some(clean)
}

fn run_stage(
    exe: &Path,
    dir: &Path,
    stage: &str,
    seconds: u64,
    hidden: bool,
    last: bool,
) -> Result<Value, &'static str> {
    let path = dir.join(format!("stage-{stage}.json"));
    let mut cmd = Command::new(exe);
    cmd.arg(format!("--benchmark-stage={stage}"))
        .arg("--benchmark-height=native");
    if hidden {
        cmd.arg("--benchmark-hidden");
    }
    if last {
        cmd.arg("--benchmark-final");
    }
    let mut child = cmd
        .env("SOLFALL_RESULT", &path)
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|_| "could not launch game")?;
    let start = Instant::now();
    let mut peak = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < Duration::from_secs(seconds + 120) => {
                peak = peak.max(windows::peak(&child));
                thread::sleep(Duration::from_millis(250));
            }
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if result.is_err() {
                    "process check failed"
                } else {
                    "stage timed out"
                });
            }
        }
    };
    if !status.success() {
        return Err("game exited with an error");
    }
    if !path.exists() {
        return Err("stopped or no result");
    }
    let raw: Value = serde_json::from_slice(&fs::read(&path).map_err(|_| "unreadable result")?)
        .map_err(|_| "invalid JSON")?;
    let mut row = validate(&raw, stage, seconds).ok_or("incomplete or mismatched result")?;
    row["peak_working_set_mib"] = json!(peak.map(|bytes: usize| bytes as f64 / 1048576.0));
    Ok(row)
}

fn metric(v: &Value) -> String {
    v.as_f64()
        .map_or_else(|| "n/a".into(), |n| format!("{n:.2}"))
}

fn review(report: &Value) -> String {
    let mut text = format!(
        "Solfall benchmark | powered-v1 | {BUILD} | {} | low graphics | AutoNoVsync\n{} | {} | {}\nHardware (installed adapters): {}\n",
        report["display"],
        report["local_time"],
        report["mode"],
        report["status"],
        report["hardware"]
    );
    for row in report["results"].as_array().unwrap() {
        text.push_str(&format!("\nStage {} | {}\n", row["stage"], row["status"]));
        if row["verified"].is_boolean() {
            text.push_str(&format!(
                "{}x{} | Engine updates/s {} | slowest 1% updates/s {} | worst {} ms | peak working set {} MiB\n{} s after {} s warm-up | {} active machines | {} ticks | {} steps/s | {} {}\n",
                row["width"], row["height"], metric(&row["engine_fps"]), metric(&row["low_1_fps"]), metric(&row["worst_ms"]),
                metric(&row["peak_working_set_mib"]), metric(&row["seconds"]),metric(&row["warmup_seconds"]),
                row["active_machines"],row["ticks"], metric(&row["steps_per_second"]), row["units"],row["unit_name"]));
        }
    }
    text
}

fn save(dir: &Path, report: &Value) -> io::Result<()> {
    for (name, data) in [
        ("report.json", serde_json::to_vec_pretty(report)?),
        ("report.txt", review(report).into_bytes()),
    ] {
        let temp = dir.join("writing.tmp");
        fs::write(&temp, data)?;
        fs::rename(temp, dir.join(name))?;
    }
    Ok(())
}

// Only reports completed by this process may reach the preview.
// Explicit fields keep local diagnostics and future additions out of submissions.
fn submission(report: &Value) -> Option<Value> {
    if report["status"] != "complete"
        || report["display"] != "native fullscreen"
        || report["build"] != BUILD
        || report["route"] != "powered-v1"
    {
        return None;
    }
    let stages = match report["mode"].as_str()? {
        "quick" => &STAGES[2..3],
        "full" => &STAGES[..5],
        "extreme" => &STAGES[..],
        _ => return None,
    };
    let rows = report["results"].as_array()?;
    if rows.len() != stages.len() {
        return None;
    }
    let hw = &report["hardware"];
    let id = hw["run_id"].as_str()?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut results = Vec::new();
    for (row, &(stage, duration)) in rows.iter().zip(stages) {
        if row["status"] != "verified" || row["verified"] != true {
            return None;
        }
        let mut clean = validate(row, stage, duration)?;
        let fields = clean.as_object_mut()?;
        for k in ["verified", "warmup_seconds", "unit_name"] {
            fields.remove(k);
        }
        clean["peak_working_set_mib"] = json!(row["peak_working_set_mib"].as_f64());
        results.push(clean);
    }
    Some(
        json!({"id":id, "build":BUILD, "route":"powered-v1","graphics":"low",
        "vsync":"AutoNoVsync","mode":report["mode"],"results":results,
        "hardware":{"cpu":hw["cpu"].as_str()?,"windows_build":hw["windows_build"].as_str()?,
            "ram_gib":hw["ram_gib"].as_f64()?,
            "graphics_adapters":hw["graphics_adapters"].as_array()?.iter().map(Value::as_str).collect::<Option<Vec<_>>>()?}}),
    )
}

#[cfg(windows)]
fn offer_submission(report: &Value) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let Some(clean) = submission(report) else {
        return Ok(());
    };
    let script = include_str!("submission.ps1");
    let path = PathBuf::from(
        env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing Windows path"))?,
    )
    .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(path)
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .stdin(Stdio::piped())
        .spawn()?;
    let result = serde_json::to_writer_pretty(child.stdin.take().unwrap(), &clean);
    let status = child.wait()?;
    result?;
    if !status.success() {
        return Err(io::Error::other("Submission dialog unavailable"));
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let hidden = env::args_os().any(|s| s == "--hidden-test");
    let current = env::current_exe()?;
    let root = current.parent().unwrap();
    let game = root.join("bin/solfall.exe");
    if !game.is_file() {
        return Err(io::Error::other(
            "Missing bin/solfall.exe. Extract the whole package.",
        ));
    }
    let mode = if hidden {
        println!("HIDDEN SMOKE TEST | Diagnostic results only");
        "hidden-test"
    } else {
        println!(
            "Solfall benchmark | powered-v1 | {BUILD} | Native fullscreen\nClose other demanding apps. Leave the game visible. Escape stops the benchmark.\nResults are saved locally. Sending a report is optional."
        );
        if env::args_os().any(|s| s == "--quick") {
            "quick"
        } else {
            match answer(
                "\n[1] Quick (30 s)  [2] Full (3 min)  [Q] Quit",
                &["1", "2"],
            )?
            .as_str()
            {
                "1" => "quick",
                "2" => match answer(
                    "Include the extreme 5000-machine stage (+30 s)? [Y/N]",
                    &["y", "n"],
                )?
                .as_str()
                {
                    "y" => "extreme",
                    "n" => "full",
                    _ => return Ok(()),
                },
                _ => return Ok(()),
            }
        }
    };
    let stages = match mode {
        "quick" => &STAGES[2..3],
        "full" => &STAGES[..5],
        _ => &STAGES[..],
    };
    let stamp = windows::timestamp();
    let dir = result_dir(&root.join("Results"), &stamp).or_else(|_| {
        println!("Results folder unavailable. Using temporary storage.");
        result_dir(&env::temp_dir().join("Solfall Benchmark"), &stamp)
    })?;
    println!(
        "Reports: {}\nChecking hardware. Allow extra time for loading and warm-up.",
        dir.display()
    );
    let mut report = json!({"route":"powered-v1","build":BUILD,"local_time":stamp,"mode":mode,
            "display":if hidden {"HIDDEN SMOKE TEST - diagnostic only"} else {"native fullscreen"},"graphics":"low","vsync":"AutoNoVsync","hardware":windows::hardware(),
            "status":"partial","results":[]});
    save(&dir, &report)?;
    for (i, &(stage, seconds)) in stages.iter().enumerate() {
        println!(
            "\n{}/{}  Stage {stage} | {seconds} s | Escape to stop",
            i + 1,
            stages.len()
        );
        let last = i + 1 == stages.len();
        let mut row = run_stage(&game, &dir, stage, seconds, hidden, last)
            .unwrap_or_else(|reason| json!({"stage":stage,"status":reason}));
        let passed = row["verified"] == true;
        if row["status"].is_null() {
            row["status"] = json!(if passed {
                "verified"
            } else {
                "verification failed"
            });
        }
        println!("Stage {stage}: {}", row["status"]);
        report["results"].as_array_mut().unwrap().push(row);
        if passed && last {
            report["status"] = json!("complete");
        }
        save(&dir, &report)?;
        if !passed {
            return Err(io::Error::other(
                "Benchmark stopped. Partial reports saved.",
            ));
        }
    }
    #[cfg(windows)]
    if !hidden && let Err(error) = offer_submission(&report) {
        eprintln!("Results saved locally. Could not open sharing dialog. {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_identity_and_exports_only_known_fields() {
        let mut raw = json!({"stage":"50","verified":true,"height":720,"width":1280,
            "warmup_seconds":3,"seconds":30,"active_machines":50,"units":30,
            "engine_fps":100,"low_1_fps":60,"worst_ms":30,"steps_per_second":20,
            "ticks":600,"unit_name":"coils","path":"private"});
        let clean = validate(&raw, "50", 30).unwrap();
        assert!(clean.get("path").is_none());
        assert_eq!(clean["ticks"], 600);
        assert_eq!(clean["unit_name"], "coils");
        assert!(validate(&raw, "250", 30).is_none());
        raw["width"] = json!(3440);
        raw["height"] = json!(1440);
        let native = validate(&raw, "50", 30).unwrap();
        assert!(review(&json!({"results":[native]})).contains("3440x1440"));
        raw["height"] = json!(0);
        assert!(validate(&raw, "50", 30).is_none());
        raw["height"] = json!(1440);
        assert!(validate(&raw, "50", 45).is_none());
        raw["steps_per_second"] = Value::Null;
        assert!(validate(&raw, "50", 30).is_none());
        raw["stage"] = json!("valley");
        assert!(validate(&raw, "valley", 30).is_none());
        raw["active_machines"] = json!(0);
        raw["ticks"] = json!(0);
        raw["units"] = json!(0);
        raw["unit_name"] = json!("none");
        assert!(validate(&raw, "valley", 30).is_some());
    }

    #[test]
    fn review_shows_interrupted_stage() {
        let report = json!({"status":"partial","results":[{"stage":"50","status":"stopped"}]});
        let text = review(&report);
        assert!(text.contains(BUILD));
        assert!(text.contains("partial") && text.contains("stopped"));
        assert!(!text.contains("Engine updates/s"));
    }
    #[test]
    fn submission_requires_a_verified_visible_run_and_excludes_local_fields() {
        let mut report = json!({"build":BUILD,"route":"powered-v1","display":"native fullscreen","mode":"quick","status":"complete","local_time":"private",
            "hardware":{"run_id":"ab".repeat(16),"cpu":"Intel CPU @ 3.60GHz","ram_gib":8,"windows_build":"22631","graphics_adapters":["Integrated"],"serial":"private"},
            "results":[{"stage":"50","width":1280,"height":720,"seconds":30,"warmup_seconds":4,"verified":true,"status":"verified","active_machines":50,"ticks":600,"units":30,"unit_name":"coils","engine_fps":50,"low_1_fps":20,"worst_ms":60,"steps_per_second":20,"log":"private"}]});
        let body = submission(&report).unwrap();
        assert!(!body.to_string().contains("private"));
        assert_eq!(body["results"][0]["units"], 30);
        assert_eq!(body, submission(&report).unwrap());
        for (key, value) in [
            ("display", "hidden"),
            ("status", "partial"),
            ("mode", "hidden-test"),
            ("mode", "full"),
        ] {
            let mut bad = report.clone();
            bad[key] = json!(value);
            assert!(submission(&bad).is_none());
        }
        report["results"][0]["units"] = json!(29);
        assert!(submission(&report).is_none());
    }
}
