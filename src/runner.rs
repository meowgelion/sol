// runs npm / git in the sol project folder and streams their output back.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub type on_line = Arc<dyn Fn(String) + Send + Sync>;
pub type on_exit = Arc<dyn Fn(Option<i32>) + Send + Sync>;

#[derive(Clone)]
pub struct process {
    child: Arc<Mutex<Option<Child>>>,
    pid: u32,
}

impl process {
    /// stop the process and everything it started (npm -> node)
    pub fn stop(&self) {
        if cfg!(windows) {
            let _ = hidden(Command::new("taskkill").args(["/PID", &self.pid.to_string(), "/T", "/F"])).status();
        } else {
            // the child leads its own process group; signal the whole group, then make sure
            let group = format!("-{}", self.pid);
            let _ = Command::new("kill").args(["-s", "TERM", "--", &group]).status();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let _ = Command::new("kill").args(["-s", "KILL", "--", &group]).stderr(Stdio::null()).status();
            });
        }
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
        }
    }
}

/// don't flash a console window on windows
fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

/// npm is a .cmd shim on windows
pub fn program(name: &str) -> String {
    if cfg!(windows) && (name == "npm" || name == "npx") { format!("{name}.cmd") } else { name.to_string() }
}

/// remove terminal color codes
pub fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for inner in chars.by_ref() {
                    if inner.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

fn pump(stream: impl Read + Send + 'static, line: on_line) {
    std::thread::spawn(move || {
        for text in BufReader::new(stream).lines().map_while(Result::ok) {
            line(strip_ansi(&text));
        }
    });
}

pub fn spawn(program_name: &str, args: &[&str], cwd: &Path, line: on_line, exit: on_exit) -> Result<process, String> {
    let mut command = Command::new(program(program_name));
    command.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // no color codes, and a new process group so stop() can take the whole tree down
    command.env("FORCE_COLOR", "0").env("no_color", "1");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    hidden(&mut command);
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!("couldn't find {program_name}. is it installed and on your PATH?")
        } else {
            format!("couldn't start {program_name}: {error}")
        }
    })?;
    let pid = child.id();
    if let Some(stdout) = child.stdout.take() {
        pump(stdout, line.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        pump(stderr, line.clone());
    }
    let child = Arc::new(Mutex::new(Some(child)));
    let watched = child.clone();
    std::thread::spawn(move || {
        loop {
            let status = {
                let mut guard = match watched.lock() {
                    Ok(guard) => guard,
                    Err(_) => return,
                };
                match guard.as_mut().map(Child::try_wait) {
                    Some(Ok(Some(status))) => Some(status.code()),
                    Some(Ok(None)) => None,
                    _ => Some(None),
                }
            };
            if let Some(code) = status {
                // give the output threads a moment to flush
                std::thread::sleep(std::time::Duration::from_millis(150));
                exit(code);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    });
    Ok(process { child, pid })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_colors() {
        assert_eq!(strip_ansi("\u{1b}[36minfo \u{1b}[0m[sol] hi\r"), "info [sol] hi");
    }

    #[cfg(unix)]
    #[test]
    fn stop_takes_down_child_processes() {
        let (tx, rx) = std::sync::mpsc::channel();
        let marker = format!("sol_ui_stop_test_{}", std::process::id());
        let process = spawn(
            "sh",
            &["-c", &format!("sh -c 'sleep 30; echo {marker}' & wait")],
            &std::env::temp_dir(),
            Arc::new(|_| {}),
            Arc::new(move |code| tx.send(code).unwrap()),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        process.stop();
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1800));
        let left = Command::new("pgrep").args(["-f", &marker]).output().unwrap();
        assert!(left.stdout.is_empty(), "children survived: {}", String::from_utf8_lossy(&left.stdout));
    }

    #[cfg(unix)]
    #[test]
    fn streams_output_and_exit_code() {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        let collected = lines.clone();
        spawn(
            "sh",
            &["-c", "echo one; echo two >&2; exit 3"],
            &std::env::temp_dir(),
            Arc::new(move |line| collected.lock().unwrap().push(line)),
            Arc::new(move |code| tx.send(code).unwrap()),
        )
        .unwrap();
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), Some(3));
        let mut lines = lines.lock().unwrap().clone();
        lines.sort();
        assert_eq!(lines, vec!["one", "two"]);
    }
}
