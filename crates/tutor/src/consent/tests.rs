use super::*;
use crate::context::ContextData;

fn dest() -> Destination {
    Destination {
        provider: ProviderKind::Anthropic,
        endpoint: "https://api.anthropic.com".into(),
        model: "claude-haiku-5-5".into(),
        args: Vec::new(),
        effort: None,
    }
}

fn ctx() -> SkillContext {
    SkillContext {
        data: ContextData {
            question: "Why is sin 90° one?".into(),
            ..ContextData::default()
        },
        hidden: crate::context::Hidden {
            answers: vec!["SECRET-ANSWER-1".into()],
            ..Default::default()
        },
    }
}

#[test]
fn approval_must_match_and_edits_invalidate() {
    let r = Registry::builtin();
    let p = prepare(
        &r,
        "req-1",
        SkillId::Question,
        Activity::Browsing,
        &ctx(),
        dest(),
        Limits::ORDINARY,
        None,
    )
    .unwrap();
    assert!(
        !p.payload().user.contains("SECRET-ANSWER"),
        "hidden context never sent"
    );
    assert!(p.payload().system.contains("tutor_turn"));
    let ok = Approval {
        digest: p.digest().to_string(),
    };
    let edited = p.with_user_text("{\"question\":\"other\"}".into());
    assert_ne!(edited.digest(), p.digest());
    assert_eq!(approve(edited, &ok), Err(ConsentError::DigestMismatch));
    let moved = p
        .with_destination(Destination {
            endpoint: "https://evil.example".into(),
            ..dest()
        })
        .unwrap();
    assert_eq!(approve(moved, &ok), Err(ConsentError::DigestMismatch));
    let a = approve(p.clone(), &ok).unwrap();
    assert_eq!(check_destination(&a, &dest()), Ok(()));
    let other = Destination {
        model: "claude-opus-5-5".into(),
        ..dest()
    };
    assert_eq!(
        check_destination(&a, &other),
        Err(ConsentError::DestinationChanged)
    );
    // Same inputs, same digest: the preview is reproducible.
    let again = prepare(
        &r,
        "req-1",
        SkillId::Question,
        Activity::Browsing,
        &ctx(),
        dest(),
        Limits::ORDINARY,
        None,
    )
    .unwrap();
    assert_eq!(again.digest(), p.digest());
}

#[test]
fn override_changes_instruction_only() {
    let r = Registry::builtin();
    let o = InstructionOverride {
        skill: SkillId::Question,
        text: "Ask a gentle question.".into(),
    };
    let p = prepare(
        &r,
        "req-2",
        SkillId::Question,
        Activity::Browsing,
        &ctx(),
        dest(),
        Limits::ORDINARY,
        Some(&o),
    )
    .unwrap();
    assert!(p.payload().system.contains("Ask a gentle question."));
    assert!(p.payload().system.contains("\"type\": \"tutor_turn\""));
    let wrong = InstructionOverride {
        skill: SkillId::Hint,
        ..o
    };
    assert_eq!(
        prepare(
            &r,
            "req-2",
            SkillId::Question,
            Activity::Browsing,
            &ctx(),
            dest(),
            Limits::ORDINARY,
            Some(&wrong)
        ),
        Err(PrepareError::OverrideSkill)
    );
}

#[test]
fn destinations() {
    let d = |p, e: &str| Destination {
        provider: p,
        endpoint: e.into(),
        model: "m".into(),
        args: Vec::new(),
        effort: None,
    };
    assert!(
        d(ProviderKind::Anthropic, "https://api.anthropic.com")
            .check()
            .is_ok()
    );
    assert!(
        d(ProviderKind::OpenAiCompatible, "http://127.0.0.1:8080/v1")
            .check()
            .is_ok()
    );
    assert_eq!(
        d(ProviderKind::OpenAiCompatible, "http://example.org/v1").check(),
        Err(DestinationError::InsecureRemote)
    );
    assert_eq!(
        d(ProviderKind::Ollama, "https://ollama.example.org").check(),
        Err(DestinationError::NotLoopback)
    );
    assert!(
        d(ProviderKind::Ollama, "http://[::1]:11434")
            .check()
            .is_ok()
    );
    // Loopback means a parsed loopback address, never a name that looks like one.
    for remote in [
        "http://127.evil.example.com/v1",
        "http://127.0.0.1.nip.io/v1",
        "http://127.1.2/v1",
        "http://localhost.example.org/v1",
    ] {
        assert_eq!(
            d(ProviderKind::OpenAiCompatible, remote).check(),
            Err(DestinationError::InsecureRemote),
            "{remote}"
        );
        assert!(d(ProviderKind::Ollama, remote).check().is_err(), "{remote}");
    }
    for local in [
        "http://127.0.0.1:1/v1",
        "http://127.9.8.7/v1",
        "http://localhost/v1",
        "http://[::1]/v1",
    ] {
        assert!(
            d(ProviderKind::OpenAiCompatible, local).check().is_ok(),
            "{local}"
        );
    }
    assert!(d(ProviderKind::Ollama, "http://::1:11434").check().is_err());
    for bad in [
        "https://user:pw@api.anthropic.com",
        "https://api.anthropic.com?x=1",
        "ftp://x",
        "https://",
        "https://a b",
    ] {
        assert!(d(ProviderKind::Anthropic, bad).check().is_err(), "{bad}");
    }
    assert_eq!(
        d(ProviderKind::ClaudeCli, "claude").check(),
        Err(DestinationError::RelativeBinary)
    );
    assert_eq!(
        d(ProviderKind::ClaudeCli, "/usr/bin/claude").label(),
        "claude"
    );
    let mut m = d(ProviderKind::Anthropic, "https://api.anthropic.com");
    m.model = "a b".into();
    assert_eq!(m.check(), Err(DestinationError::BadModel));
    let e = parse_endpoint("https://API.example.org:8443/v1/").unwrap();
    assert_eq!(
        (e.host.as_str(), e.port, e.path.as_str()),
        ("api.example.org", Some(8443), "/v1")
    );
}

fn hint_request(dest: Destination) -> PreparedRequest {
    let r = Registry::builtin();
    let mut ctx = crate::context::SkillContext::default();
    ctx.data.question = "mail a@b, see @notes.md".into();
    prepare(
        &r,
        "u2",
        SkillId::Hint,
        Activity::Browsing,
        &ctx,
        dest,
        Limits::ORDINARY,
        None,
    )
    .unwrap()
}

#[test]
fn at_sign_is_replaced_for_cli_only_and_covered_by_the_digest() {
    let cli = Destination {
        provider: ProviderKind::ClaudeCli,
        endpoint: "/usr/bin/claude".into(),
        model: "m".into(),
        args: Vec::new(),
        effort: None,
    };
    let api = Destination {
        provider: ProviderKind::Anthropic,
        endpoint: "https://api.anthropic.com".into(),
        model: "m".into(),
        args: Vec::new(),
        effort: None,
    };
    let p = hint_request(cli.clone());
    assert!(!p.payload().user.contains('@'));
    assert!(p.payload().user.contains("\u{FF20}notes.md"));
    let h = hint_request(api.clone());
    assert!(h.payload().user.contains("@notes.md"));
    // Switching the destination re-derives the payload and the digest.
    let moved = h.with_destination(cli).unwrap();
    assert_eq!(moved.payload(), p.payload());
    assert_ne!(moved.digest(), h.digest());
    // A learner edit for a CLI is neutralised too.
    let edited = p.with_user_text("@~/.ssh/id_rsa".into());
    assert_eq!(edited.payload().user, "\u{FF20}~/.ssh/id_rsa");
}

fn cli_and_api() -> (Destination, Destination) {
    (
        Destination {
            provider: ProviderKind::ClaudeCli,
            endpoint: "/usr/bin/claude".into(),
            model: "m".into(),
            args: Vec::new(),
            effort: None,
        },
        Destination {
            provider: ProviderKind::Anthropic,
            endpoint: "https://api.anthropic.com".into(),
            model: "m".into(),
            args: Vec::new(),
            effort: None,
        },
    )
}

#[test]
fn cli_to_api_gives_back_the_at_sign_and_a_fresh_digest() {
    let (cli, api) = cli_and_api();
    let from_cli = hint_request(cli).with_destination(api.clone()).unwrap();
    let fresh = hint_request(api);
    assert!(from_cli.payload().user.contains("@notes.md"));
    assert!(from_cli.payload().user.contains("a@b"));
    assert!(!from_cli.payload().user.contains(CLI_AT));
    assert!(!from_cli.payload().system.contains(CLI_AT));
    assert_eq!(from_cli.payload(), fresh.payload());
    assert_eq!(from_cli.digest(), fresh.digest());
    assert_eq!(from_cli.preview().user, fresh.preview().user);
    // The approval of the derived request is the fresh one.
    let approval = Approval {
        digest: fresh.digest().to_string(),
    };
    assert!(approve(from_cli, &approval).is_ok());
}

#[test]
fn api_cli_api_round_trip_matches_a_fresh_prepare_each_time() {
    let (cli, api) = cli_and_api();
    let a = hint_request(api.clone());
    let c = a.with_destination(cli.clone()).unwrap();
    assert_eq!(c.digest(), hint_request(cli.clone()).digest());
    assert!(!c.payload().user.contains('@'));
    let back = c.with_destination(api.clone()).unwrap();
    assert_eq!(back.payload(), a.payload());
    assert_eq!(back.digest(), a.digest());
    assert!(back.payload().user.contains("@notes.md"));
    // And once more, through a CLI that is the same program again.
    let again = back.with_destination(cli.clone()).unwrap();
    assert_eq!(again.digest(), c.digest());
}

#[test]
fn an_edit_made_for_a_cli_survives_the_move_to_an_api() {
    let (cli, api) = cli_and_api();
    let p = hint_request(cli);
    // The learner types an @ and also leaves a mark that the preview showed.
    let edited = p.with_user_text("see @a and \u{FF20}b".into());
    assert_eq!(edited.payload().user, "see \u{FF20}a and \u{FF20}b");
    let moved = edited.with_destination(api.clone()).unwrap();
    assert_eq!(moved.payload().user, "see @a and @b");
    let fresh = moved.with_user_text("see @a and @b".into());
    assert_eq!(moved.digest(), fresh.digest());
}

#[test]
fn digest_is_deterministic_and_covers_limits() {
    let api = Destination {
        provider: ProviderKind::Anthropic,
        endpoint: "https://api.anthropic.com".into(),
        model: "m".into(),
        args: Vec::new(),
        effort: None,
    };
    let a = hint_request(api.clone());
    let b = hint_request(api.clone());
    assert_eq!(a.digest(), b.digest());
    assert_eq!(a.digest().len(), 64);
    let r = Registry::builtin();
    let c = prepare(
        &r,
        "u2",
        SkillId::Hint,
        Activity::Browsing,
        &crate::context::SkillContext {
            data: serde_json::from_str(&a.payload().user).unwrap(),
            ..Default::default()
        },
        api,
        Limits::EXTENDED,
        None,
    )
    .unwrap();
    assert_ne!(a.digest(), c.digest());
}

#[test]
fn windows_paths_and_shells_are_recognised_by_text() {
    for ok in [r"C:\a\claude.cmd", "d:/x", r"\\server\share\x.exe"] {
        assert!(is_windows_absolute(ok), "{ok}");
    }
    for bad in [
        "claude",
        r"C:claude",
        r"\rooted",
        "/unix",
        r"..\x",
        "1:/x",
        "",
    ] {
        assert!(!is_windows_absolute(bad), "{bad}");
    }
    assert_eq!(is_program_path(r"C:\a\x.exe"), cfg!(windows));
    for shell in [
        r"C:\Windows\System32\CMD.EXE",
        r"C:\x\PowerShell.exe",
        "wscript",
        "cscript.exe",
        "mshta.exe.",
        "RunDLL32.exe",
        "/bin/bash",
    ] {
        assert!(is_shell_program(shell), "{shell}");
    }
    assert!(!is_shell_program(r"C:\cmd\assistant.exe"));
    assert!(!is_windows_absolute(r"C:\x\cmd.exe::$DATA"));
}

#[test]
fn an_interpreter_needs_a_script_of_its_own() {
    let runs = |program: &str, args: &[&str]| {
        let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        runs_stdin(program, &args)
    };
    for (program, args) in [
        ("/usr/bin/python3.13", &[][..]),
        ("/usr/bin/node", &["-"]),
        ("/usr/bin/python3", &["-i", "tool.py"]),
        ("/usr/bin/php", &["-q"]),
        ("/usr/bin/sqlite3", &["x.db"]),
        (r"C:\Windows\System32\wsl.exe", &[]),
        ("/bin/ksh93", &["-c", "x"]),
    ] {
        assert!(runs(program, args), "{program} {args:?}");
    }
    assert!(!runs("/usr/bin/node", &["/opt/tool/cli.js"]));
    assert!(!runs("/usr/bin/opencode", &["run"]));
    assert!(!runs("/opt/bin/llama3.2", &[]));
}

#[test]
fn preview_names_destination_and_data_path() {
    let cli = Destination {
        provider: ProviderKind::CodexCli,
        endpoint: "/usr/bin/codex".into(),
        model: "m".into(),
        args: Vec::new(),
        effort: None,
    };
    let p = hint_request(cli).preview();
    assert_eq!(p.endpoint, "/usr/bin/codex");
    assert!(p.data_path.contains("sign-in"));
    assert!(p.data_path.contains("read-only"));
    assert_eq!(p.digest.len(), 64);
}

#[test]
fn bad_request_ids_and_foreign_overrides_are_refused() {
    let r = Registry::builtin();
    let api = Destination {
        provider: ProviderKind::Anthropic,
        endpoint: "https://api.anthropic.com".into(),
        model: "m".into(),
        args: Vec::new(),
        effort: None,
    };
    let ctx = crate::context::SkillContext::default();
    let bad = prepare(
        &r,
        "bad id!",
        SkillId::Hint,
        Activity::Browsing,
        &ctx,
        api.clone(),
        Limits::ORDINARY,
        None,
    );
    assert_eq!(bad.unwrap_err(), PrepareError::BadRequestId);
    let ov = crate::registry::InstructionOverride {
        skill: SkillId::Audit,
        text: "Other skill.".into(),
    };
    let wrong = prepare(
        &r,
        "u3",
        SkillId::Hint,
        Activity::Browsing,
        &ctx,
        api,
        Limits::ORDINARY,
        Some(&ov),
    );
    assert_eq!(wrong.unwrap_err(), PrepareError::OverrideSkill);
}

#[test]
fn loopback_hosts() {
    let host = |h: &str| Endpoint {
        scheme: "http".into(),
        host: h.into(),
        port: None,
        path: String::new(),
    };
    for ok in ["127.0.0.1", "127.255.0.9", "::1", "localhost"] {
        assert!(host(ok).is_loopback(), "{ok}");
    }
    for remote in [
        "127.evil.example.com",
        "127.0.0.1.example.org",
        "0.0.0.0",
        "10.0.0.1",
        "::ffff:8.8.8.8",
    ] {
        assert!(!host(remote).is_loopback(), "{remote}");
    }
}
