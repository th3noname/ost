// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Feedback and help to OST's GitHub repo in Microsoft's place (Teams' Report
//! a problem, Give a compliment and Suggest a feature; spec
//! docs/spec/feedback-and-help.md). OST never posts anything: it opens the
//! repo's issue form in the browser, filled in with only what the reporter
//! typed and their contact answer ([`issue_url`]; GitHub gets those as the
//! page opens, even if they never submit it, which the form says first) or
//! empty with their text on the clipboard ([`blank_issue_url`]). The rest
//! (where it was sent from, versions, and the masked logs when they chose
//! to share them) goes to a file they review and attach themselves before
//! submitting on GitHub: none of it leaves the device until they do.

/// The repo feedback and help go to ("owner/name"); a build can set
/// `OST_FEEDBACK_REPO` (an upstream port points it at its own repo).
pub fn repo() -> &'static str {
    match option_env!("OST_FEEDBACK_REPO") {
        Some(r) if !r.is_empty() => r,
        _ => "RandyNorthrup/ost",
    }
}

/// The repo's address.
pub fn repo_url() -> String {
    format!("https://github.com/{}", repo())
}

/// Feedback ▸ Suggest a feature: the repo's Discussions ▸ Ideas.
pub fn ideas_url() -> String {
    format!("{}/discussions/categories/ideas", repo_url())
}

/// Help's articles on GitHub (docs/help on the branch that has them; a
/// build can set `OST_DOCS_BRANCH`).
pub fn docs_url() -> String {
    let branch = match option_env!("OST_DOCS_BRANCH") {
        Some(b) if !b.is_empty() => b,
        _ => "main",
    };
    format!("{}/blob/{branch}/docs/help", repo_url())
}

/// The privacy statement, and its section on what feedback shares.
pub fn privacy_url(section: &str) -> String {
    let anchor = if section.is_empty() {
        String::new()
    } else {
        format!("#{section}")
    };
    format!("{}/blob/main/PRIVACY.md{anchor}", repo_url())
}

/// What the form holds.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Report {
    /// "problem" (Report a problem) or "compliment" (Give a compliment).
    pub kind: String,
    /// What did you dislike? / What did you like?
    pub text: String,
    /// Where in OST it was sent from ("Settings and more", "Find in chat").
    pub area: String,
    /// What OST fills in about that place (a search's words and results).
    pub context: String,
    /// Share relevant content samples and additional log files?
    pub share_logs: bool,
    /// May we contact you about your feedback?
    pub contact: bool,
    /// Files added (screenshots and attachments).
    pub files: Vec<String>,
}

/// The file OST saves beside the report's screenshots for the reporter to
/// review and attach.
pub const DETAILS_FILE: &str = "OST report details.txt";

/// The issue's title: "Problem: " / "Compliment: " and the text's first line.
pub fn title(r: &Report) -> String {
    let lead = if r.kind == "compliment" {
        "Compliment"
    } else {
        "Problem"
    };
    let first = r
        .text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    let mut t: String = first.chars().take(80).collect();
    if first.chars().count() > 80 {
        t.push('…');
    }
    format!("{lead}: {t}")
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// The issue form for the report's kind.
fn template(r: &Report) -> &'static str {
    if r.kind == "compliment" {
        "give-a-compliment.yml"
    } else {
        "report-a-problem.yml"
    }
}

/// The new-issue address with the form filled in with only what the
/// reporter typed or chose in it: the title (from their text), their text
/// and their contact answer. They are in the address, so GitHub gets them
/// as soon as the browser opens it, even if the issue is never submitted.
/// Logs, versions, where it was sent from and file names stay on the device
/// ([`details_text`]); opening this address sends GitHub nothing else.
pub fn issue_url(r: &Report) -> String {
    let template = template(r);
    let contact = if r.contact {
        "Yes, you may contact me"
    } else {
        "No, don't contact me"
    };
    let fields = [
        ("template", template.to_string()),
        ("title", title(r)),
        ("what", r.text.clone()),
        ("contact", contact.to_string()),
    ];
    let mut url = format!("{}/issues/new?", repo_url());
    url.push_str(
        &fields
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| format!("{k}={}", enc(v)))
            .collect::<Vec<_>>()
            .join("&"),
    );
    url
}

/// The new-issue address with the report's form and nothing filled in:
/// opening it sends GitHub nothing the reporter typed (they paste it in
/// themselves).
pub fn blank_issue_url(r: &Report) -> String {
    format!("{}/issues/new?template={}", repo_url(), template(r))
}

/// What OST saves for the reporter to review and attach (DETAILS_FILE):
/// where in OST it was sent from and what OST knows about it, the version
/// and operating system, the files added, and `logs` (masked log lines,
/// only when the reporter chose to share them).
pub fn details_text(r: &Report, version: &str, os: &str, logs: &str) -> String {
    let mut t = String::from(
        "OST report details. Review this file before you attach it to the issue: it is public once posted.\n\n",
    );
    for (k, v) in [
        ("Where in OST", r.area.as_str()),
        ("OST version", version),
        ("Operating system", os),
    ] {
        if !v.is_empty() {
            t.push_str(&format!("{k}: {v}\n"));
        }
    }
    if !r.context.trim().is_empty() {
        t.push_str(&format!("\nAdd more details:\n{}\n", r.context.trim_end()));
    }
    if !r.files.is_empty() {
        t.push_str("\nScreenshots and files (in this folder):\n");
        for f in &r.files {
            let name = std::path::Path::new(f)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(f);
            t.push_str(&format!("- {name}\n"));
        }
    }
    if r.share_logs && !logs.is_empty() {
        t.push_str(
            "\nRelevant content samples and additional log files (OST masks the names and addresses it recognises. Please look through it before you post: this issue is public.)\n",
        );
        t.push_str(logs);
        t.push('\n');
    }
    t
}

// Log redaction lives in crate::redact (structured JSON fields and
// patterns); these names stay for the callers that used them here.
pub use crate::redact::{Masked, ScrubWriter, Scrubbed, mask_personal, scrub_secrets};

/// A log line as a report takes it: credentials and what identifies people
/// out ([`mask_personal`]), and also every quoted value (names, message
/// text, titles), ids (GUIDs, MRIs, thread ids) and URL queries.
pub fn mask_line(line: &str) -> String {
    use std::sync::OnceLock;
    static RES: OnceLock<Vec<(regex::Regex, &'static str)>> = OnceLock::new();
    let res = RES.get_or_init(|| {
        [
            (r#""(?:[^"\\]|\\.)*""#, "\"…\""),
            (r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}", "<email>"),
            (r"\b(?:8|28|29|48):[A-Za-z0-9:._-]+", "<mri>"),
            (r"19:[A-Za-z0-9_.@=-]+", "<thread>"),
            (r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b", "<id>"),
            (r"(https?://[^\s?#]+)[?#][^\s]*", "$1?…"),
            (r"\+\d[\d\s().-]{7,}\d|\(\d{3}\)\s?\d{3}[-.\s]\d{4}|\b\d{3}[-.\s]\d{3}[-.\s]\d{4}\b", "<number>"),
        ]
        .into_iter()
        .map(|(p, r)| (regex::Regex::new(p).expect("mask pattern"), r))
        .collect()
    });
    let mut out = mask_personal(line);
    for (re, with) in res {
        out = re.replace_all(&out, *with).into_owned();
    }
    out
}

/// The newest `n` lines of a log, masked.
pub fn masked_tail(log: &str, n: usize) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let start = lines.len().saturating_sub(n);
    lines[start..]
        .iter()
        .map(|l| mask_line(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How much of the log's end a feedback report reads: plenty for its last
/// lines, without reading a long session's whole log.
pub const LOG_TAIL_BYTES: u64 = 256 * 1024;

/// The last `max` bytes of the file at `path`, from the first whole line
/// in them (invalid UTF-8 replaced).
pub fn read_tail(path: &std::path::Path, max: u64) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    let start = len.saturating_sub(max);
    f.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    f.take(max).read_to_end(&mut buf)?;
    let from = if start > 0 {
        buf.iter()
            .position(|&b| b == b'\n')
            .map_or(buf.len(), |i| i + 1)
    } else {
        0
    };
    Ok(String::from_utf8_lossy(&buf[from..]).into_owned())
}

/// A copy of the log at `from`, every line through [`mask_line`], written
/// owner-only to `to` (Help > Collect Support Files: the file log is
/// already redacted as it is written; this takes out the ids, addresses'
/// queries and quoted text too, as a feedback report's log does).
pub fn copy_masked(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    use std::io::{BufRead, Write};
    let reader = std::io::BufReader::new(std::fs::File::open(from)?);
    let mut open = std::fs::OpenOptions::new();
    open.create(true).write(true).truncate(true);
    // Never through a symlink already at `to` (it would write the log
    // wherever the link points).
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let mut out = std::io::BufWriter::new(open.open(to)?);
    for line in reader.split(b'\n') {
        let line = line?;
        out.write_all(mask_line(&String::from_utf8_lossy(&line)).as_bytes())?;
        out.write_all(b"\n")?;
    }
    out.flush()
}

/// The operating system as the issue names it (os-release's PRETTY_NAME).
pub fn os_name() -> String {
    let pretty = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(|v| v.trim_matches('"').to_string())
        });
    let base = pretty.unwrap_or_else(|| std::env::consts::OS.to_string());
    format!("{base} ({})", std::env::consts::ARCH)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn the_log_tail_is_read_from_a_whole_line() {
        let d = std::env::temp_dir().join(format!("ost-tail-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("ost.log");
        let text: String = (0..1000).map(|i| format!("line {i:04}\n")).collect();
        std::fs::write(&p, &text).unwrap();
        let tail = read_tail(&p, 100).unwrap();
        assert!(tail.len() <= 100 && tail.starts_with("line "), "{tail:?}");
        assert!(tail.ends_with("line 0999\n"));
        assert_eq!(read_tail(&p, 1 << 20).unwrap(), text);
        // The bundle's copy is masked line by line, owner-only.
        std::fs::write(
            &p,
            "INFO chat 19:abc@thread.v2 from 8:orgid:0f1e2d3c-aaaa-bbbb-cccc-111122223333\nINFO get https://x.example/a?sig=1&q=2\n",
        )
        .unwrap();
        let out = d.join("copy.log");
        copy_masked(&p, &out).unwrap();
        let copy = std::fs::read_to_string(&out).unwrap();
        assert!(
            !copy.contains("19:abc") && !copy.contains("0f1e2d3c") && !copy.contains("q=2"),
            "{copy}"
        );
        assert_eq!(copy.lines().count(), 2);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&out).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    fn report() -> Report {
        Report {
            kind: "problem".into(),
            text: "Search shows nothing\nsecond line".into(),
            area: "Find in chat".into(),
            contact: true,
            ..Default::default()
        }
    }

    #[test]
    fn the_issue_form_holds_only_what_was_typed() {
        let mut r = report();
        r.context = "search words: secret project".into();
        r.files = vec!["/tmp/x/Screenshot 1.png".into()];
        r.share_logs = true;
        let u = issue_url(&r);
        assert!(u.starts_with("https://github.com/RandyNorthrup/ost/issues/new?template=report-a-problem.yml&title=Problem%3A+Search+shows+nothing&what=Search+shows+nothing%0Asecond+line"), "{u}");
        assert!(u.contains("&contact=Yes%2C+you+may+contact+me"));
        for absent in [
            "logs=",
            "area=",
            "version=",
            "os=",
            "details=",
            "secret",
            "Screenshot",
            "%2Ftmp",
        ] {
            assert!(!u.contains(absent), "{absent} in {u}");
        }
        let c = Report {
            kind: "compliment".into(),
            text: "Nice".into(),
            ..Default::default()
        };
        let cu = issue_url(&c);
        assert!(cu.contains("template=give-a-compliment.yml&title=Compliment%3A+Nice"));
        assert!(cu.contains("contact=No%2C+don%27t+contact+me"));
    }

    #[test]
    fn the_blank_issue_form_holds_nothing_typed() {
        let r = report();
        assert_eq!(
            blank_issue_url(&r),
            "https://github.com/RandyNorthrup/ost/issues/new?template=report-a-problem.yml"
        );
        let c = Report {
            kind: "compliment".into(),
            text: "Nice".into(),
            contact: true,
            ..Default::default()
        };
        let u = blank_issue_url(&c);
        assert!(u.ends_with("?template=give-a-compliment.yml"), "{u}");
        assert!(!u.contains("Nice") && !u.contains("contact") && !u.contains("title"));
    }

    #[test]
    fn the_rest_goes_to_a_file_to_review() {
        let mut r = report();
        r.files = vec!["/tmp/x/Screenshot 1.png".into()];
        let logs = masked_tail("INFO opened chat with ost-test1@scnetsolutions.com", 10);
        let t = details_text(&r, "OST desktop 1", "Arch Linux (x86_64)", &logs);
        assert!(
            t.contains("Where in OST: Find in chat") && t.contains("OST version: OST desktop 1")
        );
        assert!(t.contains("- Screenshot 1.png") && !t.contains("/tmp/x"));
        assert!(!t.contains("opened chat"), "logs only when shared");
        r.share_logs = true;
        let t = details_text(&r, "1", "x", &logs);
        assert!(t.contains("INFO opened chat with <email>"));
        assert!(!t.contains("ost-test1"));
    }

    #[test]
    fn logs_lose_what_identifies_people() {
        let l = r#"INFO chat opened name="Randy Northrup" thread=19:ef213c7c46cf4036b11608300e96fee4@thread.v2 from=8:orgid:4287e791-1b98-4963-8b94-281c50472683 mail=ost-test1@scnetsolutions.com url=https://x.com/a?code=abc phone +1 (555) 010-2030 auth=Bearer abc.def oid 4287e791-1b98-4963-8b94-281c50472683"#;
        let m = mask_line(l);
        for gone in [
            "Randy",
            "ef213c7c",
            "4287e791",
            "ost-test1",
            "code=abc",
            "555",
            "abc.def",
        ] {
            assert!(!m.contains(gone), "{gone} left in the masked line");
        }
        assert!(m.contains("INFO chat opened name=\"…\""));
        let t = mask_line("2026-11-10T10:00:00.123Z  INFO call 555-010-2030 took 1234567 ms");
        assert!(t.starts_with("2026-11-10T10:00:00.123Z"), "timestamps stay");
        assert!(t.contains("<number>") && t.contains("1234567"));
    }

    #[test]
    fn tokens_never_reach_the_log() {
        let jwt = "eyJ0eXAiOiJKV1QiLCJhbGciOiJSUzI1NiJ9.eyJhdWQiOiJodHRwczovL2FwaS5zcGFjZXMuc2t5cGUuY29tIn0.c2lnbmF0dXJlLXNlY3JldA";
        let lines = [
            format!("GET https://x.teams.microsoft.com/a?skypetoken={jwt}&x=1"),
            format!("header Authorization: Bearer {jwt}"),
            "Authentication: skypetoken=opaqueSKYPEsecret1234567890".to_string(),
            "X-Skypetoken: opaqueSKYPEsecret1234567890".to_string(),
            "auth=Bearer abc.def.ghi-SECRETbearer".to_string(),
            r#"{"refresh_token":"0.AXEAsecretREFRESH","access_token":"EwBsecretACCESS"}"#.to_string(),
            "refresh 0.AXEAgIvtn0K3sEqi4ivfpWB5xZZbK2vIXu1Gi5_Lrb0SECRETxxxxxxxxxxxx.AgABAwEAAABVrSpeuWamRam2jAF1XRQEAwDs_wUA9P8_SECRET".to_string(),
            "msa M.C552_BAY.0.U.-CsecretMSArefreshTokenXXXXXXXXXXXXXX".to_string(),
            format!("token Ew{}==", "A".repeat(150)),
            "Cookie: ESTSAUTH=secretCOOKIE; buid=secretCOOKIE2".to_string(),
            "Set-Cookie: SignInStateCookie=secretCOOKIE3; path=/".to_string(),
            "download https://t.blob.core.windows.net/c/f.png?sv=2020&sig=secretSAS%3D&se=2026".to_string(),
            "redirect https://login.microsoftonline.com/x#code=secretCODE&state=1".to_string(),
            "form grant_type=authorization_code&code=secretCODE2&client_secret=secretCLIENT".to_string(),
            format!("blob {}", "Q".repeat(300)),
        ];
        for (i, l) in lines.iter().enumerate() {
            // (The parameter name "client_secret" itself stays.)
            let s = scrub_secrets(l).replace("client_secret=", "client_=");
            for marker in ["secret", "SECRET", "eyJ", "AAAAAAAAAA", "QQQQQQQQQQ"] {
                assert!(!s.contains(marker), "{marker} left in line {i}");
            }
        }
        // What isn't a secret stays readable.
        let plain = "2026-11-25T10:00:00Z  INFO Teams GET https://x.teams.microsoft.com/v1/users/ME/conversations?view=msnp24Equivalent took 120 ms";
        assert_eq!(scrub_secrets(plain), plain);
        assert_eq!(
            scrub_secrets("WARN Authentication failed: HTTP 401"),
            "WARN Authentication failed: HTTP 401"
        );
    }

    #[test]
    fn personal_accounts_tokens_never_reach_the_log() {
        // The shapes a personal account's sign-in gives (captured
        // 2026-11-27): JWE service tokens with five parts, MSA tickets,
        // MSA refresh tokens, the consumer authz's answer.
        let part = |c: char, n: usize| c.to_string().repeat(n);
        let jwe = format!(
            "eyJhbGciOiJkaXIiLCJlbmMiOiJBMjU2Q0JDLUhTNTEyIiwiemlwIjoiREVGIn0..{}.{}.{}",
            part('i', 22),
            part('C', 120),
            part('t', 43)
        );
        let lines = [
            format!("x-skypetoken {jwe}"),
            format!("minted {jwe} for mtsvc"),
            format!("Authorization: Bearer {jwe}"),
            format!("Graph ticket Ew{}=", part('B', 140)),
            "refresh M.C540_SN1.0.U.-CsecretMSArefreshTokenXXXXXXXXXXXXXX!fz*abc$".to_string(),
            format!(
                r#"{{"skypeToken":{{"skypetoken":"{jwe}","expiresIn":28799,"skypeid":"live:.cid.ca2738c364862c6"}}}}"#
            ),
            format!(
                r#"{{"access_token":"{jwe}","refresh_token":"M.C540_x","id_token":"eyJabc.def.ghi"}}"#
            ),
        ];
        for (i, l) in lines.iter().enumerate() {
            let s = scrub_secrets(l);
            for marker in [
                "eyJ",
                "secret",
                "CCCCCCCCCC",
                "BBBBBBBBBB",
                "tttttttttt",
                "iiiiiiiiii",
                "M.C540",
            ] {
                assert!(!s.contains(marker), "{marker} left in line {i}");
            }
        }
        // The account's Skype ID isn't a secret and stays readable.
        assert!(scrub_secrets(&lines[5]).contains("live:.cid.ca2738c364862c6"));
    }

    #[test]
    fn the_log_writer_scrubs_whole_events() {
        use std::io::Write;
        use tracing_subscriber::fmt::MakeWriter;
        #[derive(Clone, Default)]
        struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Sink {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let sink = Sink::default();
        let make = Scrubbed({
            let s = sink.clone();
            move || s.clone()
        });
        {
            let mut w = make.make_writer();
            // A token split across two writes.
            w.write_all(b"INFO X-Skypetoken: eyJ0eXAiOiJKV1QiLCJh")
                .unwrap();
            w.write_all(b"bGciOiJSUzI1NiJ9.eyJzZWNyZXQiOjF9.c2ln\n")
                .unwrap();
        }
        let out = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        assert!(
            out.starts_with("INFO X-Skypetoken") && !out.contains("eyJ"),
            "the token was written"
        );
    }

    #[test]
    fn titles_are_short() {
        let r = Report {
            text: "x".repeat(200),
            ..Default::default()
        };
        assert_eq!(title(&r).chars().count(), "Problem: ".len() + 81);
    }
}

#[cfg(test)]
#[path = "feedback_more_tests.rs"]
mod more_tests;
