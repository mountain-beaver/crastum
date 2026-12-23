use super::stream::{Piece, ReplySplitter};
use super::svg::{SvgError, sanitize};
use super::visual::{MAX_VISUALS, PLOT_POINTS, TABLE_ROWS, VisualError, parse_visual};
use super::*;
use atlas_core::model::Mode;

fn dest() -> Destination {
    Destination {
        provider: ProviderKind::Ollama,
        endpoint: "http://127.0.0.1:11434".into(),
        model: "m".into(),
        args: Vec::new(),
    }
}

fn request(mode: ChatMode) -> ChatRequest {
    ChatRequest {
        request_id: "c-1".into(),
        thread_id: "t-1".into(),
        topic_id: None,
        topic_title: "Арифметика".into(),
        mode,
        ui_locale: "ru".into(),
        message: "Почему 2+2=4?".into(),
        history: Vec::new(),
        attachment: None,
        scene_state: None,
    }
}

fn wheel(angle: i32) -> SceneSnapshot {
    SceneSnapshot {
        kind: SceneKind::UnitCircle,
        values: vec![angle],
        lens: Some(Lens::Compare),
    }
}

fn turn(role: ChatRole, text: &str) -> ChatHistoryTurn {
    ChatHistoryTurn {
        role,
        text: text.into(),
    }
}

// ---- prompts and requests ---------------------------------------------------------------

#[test]
fn each_mode_has_its_own_pedagogy_and_the_shared_rules() {
    let texts: Vec<String> = [ChatMode::Explain, ChatMode::Guided, ChatMode::Solo]
        .into_iter()
        .map(|m| system_text(m, None))
        .collect();
    assert!(texts[0].contains("Mode: Explain") && texts[0].contains("everyday analogy"));
    assert!(texts[1].contains("Mode: Guided") && texts[1].contains("instead of refusing"));
    assert!(texts[2].contains("Mode: Solo") && texts[2].contains("smallest useful hint"));
    for t in &texts {
        assert!(t.contains(PROMPT_VERSION));
        assert!(t.contains("language of the learner's latest message"));
        assert!(t.contains("\"ui_language\""));
        assert!(t.contains("Markdown") && t.contains("$$...$$"));
        assert!(t.contains("```atlas-visual"));
        assert!(t.contains("no greeting"), "starts with the answer itself");
        assert!(
            !t.contains("scene_update"),
            "no model on the screen, no directive for one"
        );
        for old in ["plain English", "120 words", "exactly one JSON object"] {
            assert!(!t.contains(old), "{old}");
        }
    }
}

#[test]
fn every_example_of_the_prompt_passes_the_check() {
    for kind in SceneKind::ALL {
        let text = system_text(ChatMode::Explain, Some(kind));
        let blocks: Vec<&str> = text
            .split("```atlas-visual\n")
            .skip(1)
            .map(|b| b.split("\n```").next().unwrap())
            .collect();
        assert_eq!(blocks.len(), 3, "{kind}");
        for b in blocks {
            assert!(parse_visual(b, Some(kind)).is_ok(), "{kind}: {b}");
        }
    }
}

#[test]
fn the_user_text_carries_the_message_the_thread_and_the_core_readings() {
    let mut r = request(ChatMode::Explain);
    r.history = vec![
        turn(ChatRole::Learner, "Hi"),
        turn(ChatRole::Tutor, "Hello"),
    ];
    r.attachment = Some(ChatAttachment {
        kind: AttachmentKind::Note,
        label: Some("My note".into()),
        text: "sin is a height".into(),
    });
    r.scene_state = Some(wheel(45));
    let v: Value = serde_json::from_str(&user_text(&r)).unwrap();
    assert_eq!(v["message"], "Почему 2+2=4?");
    assert_eq!(v["ui_language"], "ru");
    assert_eq!(
        v["conversation"][1],
        json!({"role": "tutor", "text": "Hello"})
    );
    assert_eq!(v["attachment"]["kind"], "note");
    let scene = &v["model_on_screen"];
    assert_eq!(scene["parameters"], json!({"angle_deg": 45}));
    assert_eq!((&scene["sin"], &scene["cos"]), (&json!(0.71), &json!(0.71)));
    assert_eq!(scene["lens"], "compare");
}

#[test]
fn history_keeps_the_latest_turns_within_the_budget() {
    let many: Vec<_> = (0..40)
        .map(|i| turn(ChatRole::Learner, &format!("turn {i}")))
        .collect();
    let kept = trimmed_history(&many);
    assert_eq!(kept.len(), MAX_HISTORY_TURNS);
    assert_eq!(kept.last().unwrap().text, "turn 39");
    assert_eq!(kept[0].text, "turn 24");
    let long: Vec<_> = (0..10)
        .map(|_| turn(ChatRole::Tutor, &"ы".repeat(MAX_TURN_CHARS + 1)))
        .collect();
    let kept = trimmed_history(&long);
    assert_eq!(kept.len(), 3, "older turns are left out first");
    assert!(kept[0].text.ends_with("[…]"));
    assert!(trimmed_history(&[turn(ChatRole::Tutor, "  ")]).is_empty());
}

#[test]
fn requests_outside_their_limits_are_refused() {
    let field = |change: &dyn Fn(&mut ChatRequest)| {
        let mut r = request(ChatMode::Explain);
        change(&mut r);
        match r.check() {
            Err(ChatRequestError::Invalid { field, .. }) => field,
            other => panic!("{other:?}"),
        }
    };
    assert!(request(ChatMode::Explain).check().is_ok());
    assert_eq!(field(&|r| r.message = " \n".into()), "message");
    assert_eq!(field(&|r| r.message = "я".repeat(4001)), "message");
    assert_eq!(field(&|r| r.message = "a\u{1b}[0m".into()), "message");
    assert_eq!(field(&|r| r.ui_locale = "de".into()), "ui_locale");
    assert_eq!(field(&|r| r.topic_title = String::new()), "topic_title");
    assert_eq!(field(&|r| r.topic_id = Some("../x".into())), "topic_id");
    assert_eq!(field(&|r| r.scene_state = Some(wheel(361))), "scene_state");
    assert_eq!(
        field(&|r| {
            r.scene_state = Some(SceneSnapshot {
                kind: SceneKind::Ohm,
                values: vec![4],
                lens: Some(Lens::Top),
            })
        }),
        "scene_state"
    );
    let mut longest = request(ChatMode::Explain);
    longest.message = "я".repeat(MAX_MESSAGE_CHARS);
    assert!(longest.check().is_ok(), "counted in characters");
}

#[test]
fn protected_activities_never_get_a_free_chat() {
    for mode in [ChatMode::Explain, ChatMode::Guided, ChatMode::Solo] {
        let r = request(mode);
        for activity in [
            Activity::Task(Mode::Exam),
            Activity::Task(Mode::Review),
            Activity::Task(Mode::Solo),
            Activity::Assessment,
        ] {
            assert!(
                matches!(
                    prepare_chat(&r, activity, dest()),
                    Err(ChatRequestError::Prepare(PrepareError::Blocked(_)))
                ),
                "{mode:?} {activity:?}"
            );
        }
        for activity in [Activity::Browsing, Activity::Task(Mode::Guided)] {
            assert!(prepare_chat(&r, activity, dest()).is_ok());
        }
    }
}

#[test]
fn the_digest_covers_the_thread_the_mode_and_the_message() {
    let digest = |r: &ChatRequest| {
        let p = prepare_chat(r, Activity::Browsing, dest()).unwrap();
        assert!(p.kind().is_free_text());
        p.digest().to_owned()
    };
    let base = request(ChatMode::Explain);
    let thread = ChatRequest {
        thread_id: "t-2".into(),
        ..base.clone()
    };
    let message = ChatRequest {
        message: "Why?".into(),
        ..base.clone()
    };
    for other in [thread, message, request(ChatMode::Guided)] {
        assert_ne!(digest(&base), digest(&other));
    }
    let bad = ChatRequest {
        thread_id: "bad id!".into(),
        ..base
    };
    assert!(matches!(
        prepare_chat(&bad, Activity::Browsing, dest()),
        Err(ChatRequestError::Prepare(PrepareError::BadRequestId))
    ));
}

// ---- splitting the stream ---------------------------------------------------------------

/// Splits `reply` in pieces of `n` characters; returns the text and the visuals, after
/// checking that the streamed pieces add up to them.
fn split(reply: &str, n: usize, scene: Option<SceneKind>) -> (String, Vec<PlacedVisual>) {
    let mut s = ReplySplitter::new(scene);
    let chars: Vec<char> = reply.chars().collect();
    let mut pieces = Vec::new();
    for c in chars.chunks(n) {
        pieces.extend(s.push(&c.iter().collect::<String>()));
    }
    pieces.extend(s.finish(true));
    let (mut text, mut visuals) = (String::new(), Vec::new());
    for p in pieces {
        match p {
            Piece::Text(t) => text.push_str(&t),
            Piece::Visual(v) => {
                assert_eq!(v.at, text.encode_utf16().count(), "placed where it came");
                visuals.push(v);
            }
        }
    }
    assert_eq!((text.clone(), visuals.clone()), s.into_parts());
    (text, visuals)
}

const PLOT: &str = r#"{"kind":"function_plot","title":"y = x^2","expr":"x^2","x":[-2,2]}"#;

#[test]
fn a_visual_block_is_taken_out_of_the_text_at_any_chunking() {
    let reply = format!("Привет 👋\n\n```atlas-visual\n{PLOT}\n```\n\nКонец `x`.\n");
    for n in [1, 2, 3, 7, 1000] {
        let (text, visuals) = split(&reply, n, None);
        assert_eq!(text, "Привет 👋\n\n\nКонец `x`.\n", "pieces of {n}");
        assert_eq!(visuals.len(), 1);
        assert_eq!(visuals[0].at, "Привет 👋\n\n".encode_utf16().count());
    }
}

#[test]
fn text_is_streamed_at_once_and_only_a_possible_fence_waits() {
    let mut s = ReplySplitter::new(None);
    let text = |t: &str| vec![Piece::Text(t.to_owned())];
    assert_eq!(s.push("Sin"), text("Sin"));
    assert_eq!(s.push("e\n"), text("e\n"));
    assert_eq!(s.push("``"), vec![]);
    assert_eq!(s.push("a`` is code"), text("``a`` is code"));
    assert_eq!(s.push("\n```rust"), text("\n"));
    assert_eq!(s.push("\nfn"), text("```rust\nfn"));
}

#[test]
fn ordinary_code_and_quoted_examples_stay_text() {
    for reply in [
        "```json\n{\"kind\": \"svg\"}\n```\n".to_owned(),
        format!("````md\n```atlas-visual\n{PLOT}\n```\n````\n"),
        "```atlas-visual``` is inline\n".to_owned(),
        "~~~\n```atlas-visual\n~~~\nend".to_owned(),
        "ends in a fence ```".to_owned(),
        "```".to_owned(),
    ] {
        let (text, visuals) = split(&reply, 3, None);
        assert_eq!(text, reply);
        assert!(visuals.is_empty());
    }
}

#[test]
fn broken_visual_blocks_are_dropped_and_the_text_stays() {
    let huge = "x".repeat(stream::MAX_BLOCK_BYTES * 2);
    for body in [
        "not json",
        "{}",
        r#"{"kind":"video"}"#,
        r#"{"kind":"scene_update","params":[30]}"#,
        r#"{"kind":"function_plot","expr":"alert(1)","x":[0,1]}"#,
        &huge,
        &format!("{huge}\n{huge}\nshort"),
    ] {
        let (text, visuals) = split(
            &format!("Before\n```atlas-visual\n{body}\n```\nAfter"),
            50,
            None,
        );
        assert_eq!(text, "Before\nAfter");
        assert!(visuals.is_empty());
    }
}

#[test]
fn an_unclosed_block_counts_only_when_the_reply_is_complete() {
    let cut = format!("A\n```atlas-visual\n{PLOT}");
    assert_eq!(split(&cut, 9, None).1.len(), 1);
    for (reply, text) in [(cut.as_str(), "A\n"), ("A\n```atlas-vi", "A\n")] {
        let mut s = ReplySplitter::new(None);
        s.push(reply);
        assert!(s.finish(false).is_empty());
        assert_eq!(s.into_parts(), (text.to_owned(), Vec::new()));
    }
}

#[test]
fn the_number_of_visuals_is_bounded_and_control_characters_go() {
    let reply = format!("```atlas-visual\n{PLOT}\n```\n").repeat(MAX_VISUALS + 3);
    assert_eq!(split(&reply, 64, None).1.len(), MAX_VISUALS);
    assert_eq!(split("a\u{0}b\u{1b}[31m\r\nc", 1, None).0, "ab[31m\nc");
}

// ---- scene updates and plots ------------------------------------------------------------

#[test]
fn scene_updates_stay_within_the_bounds_of_the_core() {
    let ok = r#"{"kind":"scene_update","params":[150],"lens":"compare","start":30,"target":150,"marks":[30,150]}"#;
    let VisualBlock::SceneUpdate {
        params,
        start,
        target,
        marks,
        ..
    } = parse_visual(ok, Some(SceneKind::UnitCircle)).unwrap()
    else {
        panic!("a scene update");
    };
    assert_eq!((params, start, target), (vec![150], Some(30), Some(150)));
    assert_eq!(marks, [30, 150]);
    assert_eq!(parse_visual(ok, None), Err(VisualError::NoScene));
    for bad in [
        r#"{"kind":"scene_update","params":[400]}"#,
        r#"{"kind":"scene_update","params":[-1]}"#,
        r#"{"kind":"scene_update","params":[30.5]}"#,
        r#"{"kind":"scene_update","params":[]}"#,
        r#"{"kind":"scene_update","params":[30, 40]}"#,
        r#"{"kind":"scene_update","params":[30],"target":361}"#,
        r#"{"kind":"scene_update","params":[30],"marks":[1,2,3,4,5,6,7]}"#,
        r#"{"kind":"scene_update","params":[30],"marks":[999]}"#,
    ] {
        assert_eq!(
            parse_visual(bad, Some(SceneKind::UnitCircle)),
            Err(VisualError::Scene),
            "{bad}"
        );
    }
    let lens = r#"{"kind":"scene_update","params":[8],"lens":"wave"}"#;
    assert_eq!(
        parse_visual(lens, Some(SceneKind::Ohm)),
        Err(VisualError::Scene),
        "lenses belong to the wheel"
    );
}

#[test]
fn a_plot_is_computed_by_the_core() {
    let json =
        r#"{"kind":"function_plot","title":"T","expr":"y = x^2 - 2x","x":[-4,6],"y":[-3,10]}"#;
    let VisualBlock::FunctionPlot {
        expr,
        y,
        points,
        table,
        ..
    } = parse_visual(json, None).unwrap()
    else {
        panic!("a plot");
    };
    assert_eq!(expr, "x^2 - 2x");
    assert_eq!(y, (-3.0, 10.0));
    assert_eq!((points.len(), table.len()), (PLOT_POINTS, TABLE_ROWS));
    assert_eq!(points[0], (-4.0, Some(24.0)));
    assert_eq!(points[PLOT_POINTS - 1], (6.0, Some(24.0)));
    assert_eq!(table[4], (1.0, Some(-1.0)));
}

#[test]
fn undefined_values_and_poles_are_gaps() {
    let plot = |json: &str| match parse_visual(json, None) {
        Ok(VisualBlock::FunctionPlot { points, y, .. }) => (points, y),
        other => panic!("{other:?}"),
    };
    let (points, _) = plot(r#"{"kind":"function_plot","expr":"sqrt(x)","x":[-1,1]}"#);
    assert_eq!((points[0].1, points[200].1), (None, Some(1.0)));
    let (points, y) = plot(r#"{"kind":"function_plot","expr":"1/x","x":[-1,1]}"#);
    assert_eq!(points[100], (0.0, None), "the pole itself");
    assert!(y.1 < 100.0, "the range is not stretched by the pole: {y:?}");
    let (points, _) = plot(r#"{"kind":"function_plot","expr":"tan(x)","x":[0,3],"y":[-5,5]}"#);
    assert!(
        points
            .windows(2)
            .all(|w| !matches!((w[0].1, w[1].1), (Some(a), Some(b)) if a > 5.0 && b < -5.0)),
        "no line across the pole"
    );
    let (_, y) = plot(r#"{"kind":"function_plot","expr":"3","x":[0,1]}"#);
    assert_eq!(y, (2.0, 4.0), "a constant still has a height");
}

#[test]
fn plots_outside_the_limits_are_refused() {
    let get = |json: &str| parse_visual(json, None).unwrap_err();
    for expr in ["window.x", "x;x", "fetch(x)", "y", "x = 2"] {
        let json = json!({"kind": "function_plot", "expr": expr, "x": [0, 1]}).to_string();
        assert!(matches!(get(&json), VisualError::Expr(_)), "{expr}");
    }
    for x in ["[1,1]", "[2,1]", "[0,1e300]"] {
        let json = format!(r#"{{"kind":"function_plot","expr":"x","x":{x}}}"#);
        assert_eq!(get(&json), VisualError::Range, "{x}");
    }
    assert_eq!(
        get(r#"{"kind":"function_plot","expr":"ln(x)","x":[-2,-1]}"#),
        VisualError::Undefined
    );
    let title =
        json!({"kind": "function_plot", "title": "t".repeat(121), "expr": "x", "x": [0, 1]});
    assert_eq!(get(&title.to_string()), VisualError::Title);
}

// ---- SVG --------------------------------------------------------------------------------

const HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">"#;

fn svg(inner: &str) -> Result<String, SvgError> {
    sanitize(&format!(r#"<svg viewBox="0 0 10 10">{inner}</svg>"#))
}

#[test]
fn a_plain_diagram_survives() {
    let inner = r##"<g transform="translate(1, 2) rotate(45)"><circle cx="5" cy="5" r="2" fill="#fa0" stroke="currentColor" stroke-width="1.5px"/><path d="M0 0 L10,10 Z" fill="none"/><text x="1" y="2" font-size="12" text-anchor="middle">p⁺ &lt; Протон</text></g>"##;
    assert_eq!(svg(inner).unwrap(), format!("{HEAD}{inner}</svg>"));
}

#[test]
fn arrows_keep_working_under_names_of_their_own() {
    let out = svg(r##"<defs><marker id="arrow" markerWidth="6" orient="auto"><path d="M0 0 L6 3"/></marker></defs><line x1="0" y1="0" x2="9" y2="9" marker-end="url(#arrow)"/>"##).unwrap();
    let id = out
        .split("id=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert!(id.starts_with("av") && id.ends_with("-arrow"), "{id}");
    assert!(out.contains(&format!("marker-end=\"url(#{id})\"")));
}

#[test]
fn a_size_becomes_a_view_box_and_the_size_goes() {
    let out = sanitize(
        "<svg width='40px' height='20' fill='none' onload='x()'><rect width='4' height='2'/></svg>",
    )
    .unwrap();
    assert_eq!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20" fill="none"><rect width="4" height="2"/></svg>"#
    );
}

/// Attack inputs around one harmless circle: each is refused or comes out without a trace.
#[test]
fn hostile_svg_never_comes_through() {
    let vectors = [
        "<script>alert(1)</script>",
        "<SCRIPT>alert(1)</SCRIPT>",
        "<script href='https://evil.example/x.js'/>",
        "<script>if (a < b) alert(1)</script>",
        "<svg:script xmlns:svg='http://www.w3.org/2000/svg'>alert(1)</svg:script>",
        "<foreignObject><body xmlns='http://www.w3.org/1999/xhtml'><img src='x' onerror='alert(1)'/></body></foreignObject>",
        "<image href='https://evil.example/a.png'/>",
        "<image xlink:href='data:image/svg+xml;base64,PHN2Zz4='/>",
        "<use href='https://evil.example/a.svg#x'/>",
        "<use href='#x'/>",
        "<a href='javascript:alert(1)'><rect width='9' height='9'/></a>",
        "<a xlink:href='java&#115;cript:alert(1)'><rect width='9' height='9'/></a>",
        "<style>@import 'https://evil.example/a.css';</style>",
        "<style>* { background: url(https://evil.example) }</style>",
        "<animate attributeName='href' values='javascript:alert(1)'/>",
        "<set attributeName='onmouseover' to='alert(1)'/>",
        "<rect onclick='alert(1)' width='1' height='1'/>",
        "<rect ONLOAD='alert(1)' width='1' height='1'/>",
        "<rect on:click='alert(1)' width='1' height='1'/>",
        "<rect style='background:url(https://evil.example)' width='1' height='1'/>",
        "<rect fill='url(https://evil.example/a.svg#p)' width='1' height='1'/>",
        "<rect fill='url(#p)' width='1' height='1'/>",
        "<rect fill='var(--x)' width='1' height='1'/>",
        "<rect fill='javascript:alert(1)' width='1' height='1'/>",
        "<rect fill='red;background:url(//evil.example)' width='1' height='1'/>",
        "<rect fill='red\" onload=\"alert(1)' width='1' height='1'/>",
        "<rect fill='red&quot; onload=&quot;alert(1)' width='1' height='1'/>",
        "<line marker-end='url(https://evil.example#a)' x1='1'/>",
        "<line marker-end='url(#a) url(//evil.example)' x1='1'/>",
        "<marker id='a\"><script>alert(1)</script>'/>",
        "<text font-family='x\" onload=\"alert(1)'>a</text>",
        "<text>&lt;script&gt;alert(1)&lt;/script&gt;</text>",
        "<text>&#60;img src=x onerror=alert(1)&#62;</text>",
        "<title><img src=x onerror=alert(1)></title>",
        "<title><style><!--</style><img src=x onerror=alert(1)>--></title>",
        "<desc><iframe src='https://evil.example'></iframe></desc>",
        "<iframe src='https://evil.example'/>",
        "<math><mtext><img src='x' onerror='alert(1)'/></mtext></math>",
        "<svg viewBox='0 0 1 1'><script>alert(1)</script></svg>",
        "<path d='M0 0\" onload=\"alert(1)'/>",
        "<path d='url(javascript:alert(1))'/>",
        "<g transform='translate(1) url(//evil.example)'/>",
        "<!-- --><script>alert(1)</script><!-- -->",
        "<!--><script>alert(1)</script>-->",
        "<![CDATA[<script>alert(1)</script>]]>",
        "<?xml-stylesheet href='https://evil.example/a.css'?>",
        "<text>&xxe;</text>",
        "<rect width='1' height='1' data-x='javascript:alert(1)' class='x' id='app'/>",
    ];
    for v in vectors {
        let Ok(out) = svg(&format!("<circle cx='5' cy='5' r='2'/>{v}")) else {
            continue;
        };
        assert!(out.contains("<circle"), "the rest stays: {v}");
        // Text content is escaped, so it may name anything without being markup.
        let markup = without_text(&out).to_lowercase();
        for bad in [
            "script",
            "foreign",
            "image",
            "<use",
            "<a",
            "style",
            "animate",
            "<set",
            " on",
            "href",
            "javascript",
            "evil",
            "var(",
            "data:",
            "iframe",
            "<img",
            "title",
            "desc",
            "math",
            "class",
            "cdata",
            "<!",
            "<?",
            "id=\"app",
        ] {
            assert!(!markup.contains(bad), "{bad:?} from {v}: {out}");
        }
        assert_eq!(out.matches("<svg").count(), 1, "{v}");
        // The output is stable under a second pass, so it is well formed for this parser.
        assert!(sanitize(&out).is_ok(), "{v}");
    }
}

/// The markup of an output without the text between its tags.
fn without_text(svg: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in svg.chars() {
        inside |= c == '<';
        if inside {
            out.push(c);
        }
        inside &= c != '>';
    }
    out
}

#[test]
fn malformed_forbidden_and_oversized_svg_is_refused_as_a_whole() {
    use SvgError::*;
    let deep = format!("{}{}", "<g>".repeat(30), "</g>".repeat(30));
    let many = "<path d='M0 0'/>".repeat(svg::MAX_ELEMENTS + 1);
    for (inner, error) in [
        ("<g><circle r='1'/>", Malformed),
        ("<g></rect>", Malformed),
        ("<rect width=1 />", Malformed),
        ("<rect x='1' x='2'/>", Malformed),
        ("<rect x='1'y='2'/>", Malformed),
        ("<text>a & b</text>", Malformed),
        ("<text>&nbsp;</text>", Forbidden),
        ("<text>&#0;</text>", Malformed),
        ("<![CDATA[x]]>", Forbidden),
        ("<g/>", Empty),
        ("<foreignObject><p>x</p></foreignObject>", Empty),
        (deep.as_str(), TooLarge),
        (many.as_str(), TooLarge),
    ] {
        assert_eq!(svg(inner).unwrap_err(), error, "{inner:.60}");
    }
    for (whole, error) in [
        ("", Root),
        ("text", Malformed),
        ("<html><svg viewBox='0 0 1 1'/></html>", Root),
        ("<svg><circle r='1'/></svg>", Root),
        ("<svg viewBox='0 0 0 5'><circle r='1'/></svg>", Root),
        (
            "<!DOCTYPE svg [<!ENTITY x 'y'>]><svg viewBox='0 0 1 1'/>",
            Forbidden,
        ),
        (
            "<svg viewBox='0 0 1 1'><circle r='1'/></svg><script>alert(1)</script>",
            Root,
        ),
    ] {
        assert_eq!(sanitize(whole).unwrap_err(), error, "{whole}");
    }
    let huge = " ".repeat(svg::MAX_SVG_BYTES + 1);
    assert_eq!(sanitize(&huge), Err(TooLarge));
}

// ---- wire shapes ------------------------------------------------------------------------

#[test]
fn events_have_the_shapes_the_page_reads() {
    let visual = PlacedVisual {
        at: 3,
        block: parse_visual(
            r#"{"kind":"scene_update","params":[90]}"#,
            Some(SceneKind::UnitCircle),
        )
        .unwrap(),
    };
    assert_eq!(
        serde_json::to_value(ChatEvent::Visual { seq: 2, visual }).unwrap(),
        json!({"kind": "visual", "seq": 2, "at": 3,
               "block": {"kind": "scene_update", "scene": "unit_circle", "params": [90], "marks": []}})
    );
    assert_eq!(
        serde_json::to_value(ChatEvent::Error {
            seq: 4,
            code: "cancelled",
            detail_key: "chat.error.cancelled".into(),
            partial_text: "Half".into()
        })
        .unwrap(),
        json!({"kind": "error", "seq": 4, "code": "cancelled",
               "detail_key": "chat.error.cancelled", "partial_text": "Half"})
    );
}

#[test]
fn svg_markers_do_not_use_markers() {
    // Each level would multiply the drawing: a few of them stop the window.
    let out = sanitize(
        r#"<svg viewBox="0 0 9 9"><defs><g marker-end="url(#b)"><marker id="a" marker-start="url(#b)"><g><path d="M0 0L1 1" marker-end="url(#b)"/></g></marker></g><marker id="b"><path d="M0 0L1 1"/></marker></defs><path d="M0 0L9 9" marker-mid="url(#a)" marker-end="url(#a)"/></svg>"#,
    )
    .unwrap();
    let (first, rest) = out.split_once("</marker>").unwrap();
    let marker = &first[first.find("<marker").unwrap()..];
    assert!(!marker.contains("url("), "{marker}");
    assert!(
        marker.contains(r#"marker-start="none" marker-end="none""#),
        "{marker}"
    );
    assert_eq!(rest.matches("marker-end=\"url(").count(), 1, "{rest}");
    assert!(!out.contains("marker-mid"), "{out}");
}
