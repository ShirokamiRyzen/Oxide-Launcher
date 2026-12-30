use crate::models::{JavaInstallation, ManagedRuntime};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

/// Discovers Java installations on the system and parses their major versions.
pub fn detect_java_installations() -> Vec<JavaInstallation> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        candidates.push(PathBuf::from(java_home).join("bin").join(java_exe_name()));
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let exe = dir.join(java_exe_name());
            if exe.is_file() {
                candidates.push(exe);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let roots = [
            r"C:\Program Files\Java",
            r"C:\Program Files\Eclipse Adoptium",
            r"C:\Program Files\Microsoft",
            r"C:\Program Files\Zulu",
            r"C:\Program Files\BellSoft",
            r"C:\Program Files\Amazon Corretto",
            r"C:\Program Files\GraalVM",
        ];
        for root in roots {
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.flatten() {
                    let exe = entry.path().join("bin").join("java.exe");
                    if exe.is_file() {
                        candidates.push(exe);
                    }
                }
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        for root in ["/usr/lib/jvm", "/Library/Java/JavaVirtualMachines"] {
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.flatten() {
                    let linux_exe = entry.path().join("bin").join("java");
                    if linux_exe.is_file() {
                        candidates.push(linux_exe);
                    }
                    let mac_exe = entry.path().join("Contents/Home/bin/java");
                    if mac_exe.is_file() {
                        candidates.push(mac_exe);
                    }
                }
            }
        }
    }

    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for cand in candidates {
        let canonical = std::fs::canonicalize(&cand).unwrap_or(cand);
        if !seen.insert(canonical.clone()) {
            continue;
        }
        if let Some(info) = probe_java(&canonical) {
            results.push(JavaInstallation {
                path: info.path,
                major_version: info.major_version,
            });
        }
    }

    results.sort_by(|a, b| b.major_version.cmp(&a.major_version));
    results
}

fn java_exe_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    }
}

pub struct ProbedJava {
    pub path: PathBuf,
    pub major_version: u32,
    pub raw_version: String,
}

pub fn probe_java(path: &Path) -> Option<ProbedJava> {
    let mut cmd = Command::new(path);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let output = cmd.output().ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let combined = format!("{}\n{}", stderr, stdout);

    let raw_version = extract_quoted_version(&combined).unwrap_or_else(|| "unknown".into());
    let major_version = parse_java_major(&raw_version)?;

    Some(ProbedJava {
        path: path.to_path_buf(),
        major_version,
        raw_version,
    })
}

fn extract_quoted_version(text: &str) -> Option<String> {
    let start = text.find('"')? + 1;
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

pub fn parse_java_major(raw: &str) -> Option<u32> {
    let parts: Vec<&str> = raw.split('.').collect();
    if parts.first() == Some(&"1") {
        parts.get(1)?.parse::<u32>().ok()
    } else {
        let first = parts.first()?;
        let digits: String = first.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<u32>().ok()
    }
}

/// Picks the best Java path from config, managed runtimes, or system installations.
pub fn resolve_java_path(
    instance_java: Option<&str>,
    global_java: Option<&str>,
    managed: &[ManagedRuntime],
    detected: &[JavaInstallation],
    mc_version: &str,
) -> PathBuf {
    if let Some(p) = instance_java
        && !p.trim().is_empty()
    {
        return PathBuf::from(p);
    }
    if let Some(p) = global_java
        && !p.trim().is_empty()
    {
        return PathBuf::from(p);
    }

    let required = required_java_major(mc_version);
    if let Some(found) = managed.iter().find(|r| r.major_version == required) {
        return found.java_exe.clone();
    }
    if let Some(found) = managed.iter().find(|r| r.major_version >= required) {
        return found.java_exe.clone();
    }
    if let Some(found) = detected.iter().find(|j| j.major_version >= required) {
        return found.path.clone();
    }
    if let Some(first) = managed.first() {
        return first.java_exe.clone();
    }
    if let Some(first) = detected.first() {
        return first.path.clone();
    }
    PathBuf::from("java")
}

pub fn required_java_major(mc_version: &str) -> u32 {
    let parts: Vec<u32> = mc_version
        .split('.')
        .filter_map(|s| {
            let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<u32>().ok()
        })
        .collect();
    let major = parts.first().copied().unwrap_or(1);
    if major >= 26 {
        return 25;
    }
    if major >= 2 {
        return 21;
    }
    let minor = parts.get(1).copied().unwrap_or(20);
    let patch = parts.get(2).copied().unwrap_or(0);
    if minor >= 21 || (minor == 20 && patch >= 5) {
        21
    } else if minor >= 17 {
        17
    } else {
        8
    }
}
