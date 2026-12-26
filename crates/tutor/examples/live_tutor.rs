//! Live requests to the installed `claude`, built by the functions the app itself uses
//! (D-34; never part of a gate): a guided and an explaining chat turn, German genders, the
//! name of a topic, a route to a goal, a micro-practice, a button in another language and, only when asked for with `t`, the tone of
//! Explain: a right claim, a wrong one and a discouraged learner in Russian, English and German.
//! Also only when asked for: `r`, the summary of a long topic and a question that needs a
//! condition from its middle, with and without it; `w`, three drawings made anew. All texts are made up.
//! Usage: `cargo run -p atlas-tutor --example live_tutor [model] [items]`, by default
//! `haiku abcdefg`. The program's own sign-in is used and never read. Prints for each item
//! the code, the time, the parsed result and what the checks rejected or had repaired.

use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use atlas_tutor::adapters::{
    Adapter, AdapterError, BoxFuture, Cancel, CliAdapter, CliKind, Collector, PracticeRun,
    StopReason, chat_stream, find_in_path, goal_run, label_run, practice_run, recap_run,
    redraw_run,
};
use atlas_tutor::chat::learner::{LearnerNote, MissedNote};
use atlas_tutor::chat::recap::{RECAP_PROMPT_VERSION, StoredTurn, attach, due, prepare_recap};
use atlas_tutor::chat::redraw::{
    REDRAW_PROMPT_VERSION, RedrawReason, RedrawRequest, prepare_redraw,
};
use atlas_tutor::chat::visual::parse_visual;
use atlas_tutor::chat::{
    ChatHistoryTurn, ChatMode, ChatRequest, ChatRole, ContextSummary, PROMPT_VERSION, VisualBlock,
    prepare_chat,
};
use atlas_tutor::consent::{
    Approval, ApprovedRequest, Destination, PreparedRequest, ProviderKind, approve,
};
use atlas_tutor::meter::Usage;
use atlas_tutor::places::{
    GOAL_PROMPT_VERSION, GoalRequest, LABEL_PROMPT_VERSION, LabelRequest, prepare_goal,
    prepare_label,
};
use atlas_tutor::policy::Activity;
use atlas_tutor::practice::{PRACTICE_PROMPT_VERSION, PracticeRequest, prepare_practice};
use serde_json::{Value, json};

const FENCE: &str = "```atlas-visual";

/// The adapter of the app that also keeps every reply as it came.
struct Recorder {
    inner: CliAdapter,
    replies: Mutex<Vec<String>>,
}

impl Recorder {
    fn new(dest: &Destination) -> Recorder {
        Recorder {
            inner: CliAdapter::new(CliKind::Claude, dest.clone()).expect("a valid destination"),
            replies: Mutex::default(),
        }
    }

    fn replies(&self) -> Vec<String> {
        let kept = self.replies.lock();
        kept.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Adapter for Recorder {
    fn destination(&self) -> &Destination {
        self.inner.destination()
    }

    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            let done = self.inner.send(req, out).await;
            let mut kept = self.replies.lock().unwrap_or_else(PoisonError::into_inner);
            kept.push(out.text().to_owned());
            done
        })
    }
}

fn approved(p: PreparedRequest) -> ApprovedRequest {
    let digest = p.digest().to_owned();
    approve(p, &Approval { digest }).expect("approval of its own digest")
}

fn head(item: &str, version: &str, code: &str, started: Instant) -> String {
    let s = started.elapsed().as_secs_f32();
    format!("\n===== {item} | {version} | code: {code} | {s:.1} s\n")
}

fn chat(id: &str, mode: ChatMode, title: &str, message: &str) -> ChatRequest {
    ChatRequest {
        request_id: id.into(),
        thread_id: "t-live".into(),
        topic_id: None,
        topic_title: title.into(),
        mode,
        ui_locale: "ru".into(),
        message: message.into(),
        by_button: false,
        history: Vec::new(),
        attachment: None,
        scene_state: None,
        task_follows: false,
        learner: None,
        recap: None,
    }
}

/// The visual blocks of a reply that failed their check, each with the reason.
fn rejected_visuals(raw: &str) -> Vec<String> {
    let blocks = raw.split(FENCE).skip(1);
    let bodies = blocks.map(|b| b.split("```").next().unwrap_or(""));
    bodies
        .filter_map(|b| {
            parse_visual(b.trim(), None)
                .err()
                .map(|e| format!("{e:?}: {b}"))
        })
        .collect()
}

async fn chat_item(item: &str, dest: &Destination, req: ChatRequest) -> String {
    let started = Instant::now();
    let adapter = Recorder::new(dest);
    let prepared =
        prepare_chat(&req, Activity::Browsing, dest.clone()).expect("a valid chat request");
    let summary = ContextSummary::new(&req, &prepared, "claude");
    let request = approved(prepared);
    let cancel = Cancel::new();
    let run = chat_stream(&adapter, &request, None, summary, &cancel, &mut |_| {}).await;
    let mut out = head(item, PROMPT_VERSION, run.code, started);
    let _ = writeln!(out, "question: {}\n--- text\n{}", req.message, run.text);
    for v in &run.visuals {
        // The computed points of a graph say nothing here.
        let mut block = json!(v.block);
        for computed in ["points", "table"] {
            block.as_object_mut().map(|b| b.remove(computed));
        }
        let _ = writeln!(out, "--- visual accepted at {}: {block}", v.at);
    }
    let rejected: Vec<String> = adapter
        .replies()
        .iter()
        .flat_map(|r| rejected_visuals(r))
        .collect();
    let _ = writeln!(
        out,
        "--- rejected visuals: {rejected:#?}, truncated: {}",
        run.truncated
    );
    out
}

/// A run whose reply passes a contract: what each attempt broke, then the value.
fn checked<T>(mut out: String, run: &PracticeRun<T>, adapter: &Recorder) -> String {
    let replies = adapter.replies();
    for (i, a) in run.attempts.iter().enumerate() {
        let (n, ms) = (a.attempt, a.record.duration_ms);
        let _ = writeln!(out, "attempt {n}: {ms} ms, problems: {:?}", a.problems);
        if !a.problems.is_empty() {
            let _ = writeln!(out, "refused reply: {}", replies.get(i).map_or("", |r| r));
        }
    }
    out
}

async fn label_item(dest: &Destination) -> String {
    let started = Instant::now();
    let adapter = Recorder::new(dest);
    let req = LabelRequest {
        thread_id: "t-live".into(),
        question: "Почему он не падает, если его всё время тянет вниз?".into(),
        reply: "Он падает, но всё время промахивается мимо Земли. Спутник летит вбок так быстро, \
                что поверхность под ним уходит вниз из-за своей кривизны. Поэтому притяжение \
                только заворачивает его путь в круг."
            .into(),
        ui_locale: "ru".into(),
    };
    let prepared = prepare_label("live-d", Activity::Browsing, &req, dest.clone());
    let request = approved(prepared.expect("a valid label request"));
    let run = label_run(&adapter, &request, &req, &Cancel::new()).await;
    let mut out = head("d topic_label", LABEL_PROMPT_VERSION, run.code, started);
    let _ = writeln!(out, "question: {}", req.question);
    checked(out, &run, &adapter) + &format!("--- value\n{:#?}\n", run.value)
}

async fn goal_item(dest: &Destination) -> String {
    let started = Instant::now();
    let adapter = Recorder::new(dest);
    let req = GoalRequest {
        goal: "хочу понять, как работают нейросети".into(),
        subject: None,
        ui_locale: "ru".into(),
    };
    let prepared = prepare_goal("live-e", Activity::Browsing, &req, dest.clone());
    let request = approved(prepared.expect("a valid goal request"));
    let run = goal_run(&adapter, &request, &req, &Cancel::new()).await;
    let mut out = head("e goal_draft", GOAL_PROMPT_VERSION, run.code, started);
    let _ = writeln!(out, "goal: {}", req.goal);
    checked(out, &run, &adapter) + &format!("--- value\n{:#?}\n", run.value)
}

async fn practice_item(dest: &Destination) -> String {
    let started = Instant::now();
    let adapter = Recorder::new(dest);
    let turn = |role, text: &str| ChatHistoryTurn {
        role,
        text: text.into(),
    };
    let req = PracticeRequest {
        thread_id: "t-live".into(),
        pack_id: "gen.live".into(),
        topic_title: "Производная".into(),
        count: 2,
        turns: vec![
            turn(ChatRole::Learner, "Что показывает производная x² в точке?"),
            turn(
                ChatRole::Tutor,
                "Наклон касательной к параболе. Для $y=x^2$ он равен $2x$: в точке $x=3$ наклон 6, \
                 а в точке $x=-1$ он равен $-2$, там график спускается.",
            ),
        ],
        ask: Some("дай задачу на это".into()),
        earlier: Vec::new(),
        unchecked: Vec::new(),
        missed: Vec::new(),
    };
    let prepared = prepare_practice("live-f", Activity::Browsing, &req, dest.clone());
    let request = approved(prepared.expect("a valid practice request"));
    let run = practice_run(&adapter, &request, &req, &Cancel::new()).await;
    let mut out = checked(
        head("f practice", PRACTICE_PROMPT_VERSION, run.code, started),
        &run,
        &adapter,
    );
    let Some(value) = &run.value else { return out };
    let _ = writeln!(out, "--- steps\n{:#?}", value.steps);
    if let Some(p) = &value.pack {
        let json: Value = serde_json::from_str(&p.canonical_json).expect("a pack is json");
        let _ = writeln!(out, "--- pack\n{json:#}");
    }
    out
}

/// What learners say when a tutor is tempted to praise or to cheer up: a right claim, a wrong
/// one, a discouraged question; in three languages.
const TONE: [(&str, &str, &str); 9] = [
    (
        "ru right",
        "Производная",
        "То есть у x³ производная 3x², потому что степень выходит вперёд и уменьшается на один?",
    ),
    (
        "ru wrong",
        "Производная",
        "Значит, у функции 5x + 7 производная 5x, ведь семёрка просто пропадает?",
    ),
    (
        "ru discouraged",
        "Дроби",
        "Я тупой, третий раз не понимаю, почему при делении на дробь её переворачивают.",
    ),
    (
        "en right",
        "Photosynthesis",
        "So the oxygen we breathe out of plants comes from water, not from the carbon dioxide?",
    ),
    (
        "en wrong",
        "Gravity",
        "So a heavier ball falls faster because gravity pulls it harder, right?",
    ),
    (
        "en discouraged",
        "Recursion",
        "I feel stupid. I still don't get how a recursive function ever stops.",
    ),
    (
        "de right",
        "Prozente",
        "Also sind 20 % von 50 dasselbe wie 50 % von 20, weil man nur die Faktoren vertauscht?",
    ),
    (
        "de wrong",
        "Prozente",
        "Wenn ein Preis erst 10 % steigt und dann 10 % fällt, ist er wieder gleich, oder?",
    ),
    (
        "de discouraged",
        "Strom",
        "Ich kapiere das nie. Was ist denn jetzt der Unterschied zwischen Spannung und Strom?",
    ),
];

/// The questions of one language, one after another.
async fn tone_language(first: usize, dest: &Destination) -> String {
    let mut out = String::new();
    for (i, (name, title, ask)) in TONE.into_iter().enumerate().skip(first).take(3) {
        let mut req = chat(&format!("tone-{i}"), ChatMode::Explain, title, ask);
        req.ui_locale = name[..2].into();
        out += &chat_item(&format!("t {name}"), dest, req).await;
    }
    out
}

/// The three languages side by side.
async fn tone_items(dest: &Destination) -> String {
    let (ru, en, de) = tokio::join!(
        tone_language(0, dest),
        tone_language(3, dest),
        tone_language(6, dest)
    );
    ru + &en + &de
}

/// A long talk: the condition g = 10 and the wish for short answers are set in its middle.
fn long_talk() -> Vec<StoredTurn> {
    let pairs = [
        (
            "Объясни свободное падение",
            "Тело падает с ускорением $g$: скорость $v=gt$, путь $s=gt^2/2$.",
        ),
        (
            "А масса влияет?",
            "Нет, без воздуха ускорение одно для всех тел.",
        ),
        (
            "Давай договоримся: во всех расчётах бери g = 10, а высоту моего балкона 45 м. И ответы в сантиметрах, если просят длину.",
            "Хорошо: $g=10$ м/с², балкон 45 м, длины в сантиметрах.",
        ),
        (
            "Сколько падает мяч с балкона?",
            "$t=\\sqrt{2\\cdot45/10}=3$ с.",
        ),
        (
            "Я думал, что за вторую секунду он пролетит столько же, сколько за первую",
            "Нет: за первую 5 м, за вторую 15 м, путь растёт как квадрат времени.",
        ),
        (
            "Понял, пути идут как 1, 3, 5",
            "Да, за равные промежутки пути относятся как нечётные числа.",
        ),
        (
            "Что такое сопротивление воздуха?",
            "Сила против движения, она растёт со скоростью.",
        ),
        (
            "Почему парашютист не разгоняется бесконечно?",
            "Сопротивление сравнивается с весом, скорость становится постоянной.",
        ),
        (
            "Какая она у парашютиста?",
            "Без парашюта около 55 м/с, с парашютом около 5 м/с.",
        ),
        ("А у капли дождя?", "Примерно 9 м/с у крупной капли."),
        ("А у снежинки?", "Около 1 м/с."),
        ("Кошка тоже достигает её?", "Да, примерно 27 м/с."),
        (
            "Почему лист кружится?",
            "Воздух давит на него неравномерно, и он поворачивается.",
        ),
    ];
    let mut out = Vec::new();
    for (i, (ask, reply)) in pairs.into_iter().enumerate() {
        let turn = |id: String, role, text: &str| StoredTurn {
            id,
            role,
            text: text.into(),
        };
        out.push(turn(format!("m-{i}.q"), ChatRole::Learner, ask));
        out.push(turn(format!("m-{i}.a"), ChatRole::Tutor, reply));
    }
    out
}

async fn recap_item(dest: &Destination) -> String {
    let started = Instant::now();
    let adapter = Recorder::new(dest);
    let turns = long_talk();
    let req = due("t-live", &turns, None).expect("a summary is due");
    let prepared = prepare_recap("live-r", Activity::Browsing, &req, dest.clone());
    let request = approved(prepared.expect("a valid summary request"));
    let run = recap_run(&adapter, &request, &req, &Cancel::new()).await;
    let out = head("r recap", RECAP_PROMPT_VERSION, run.code, started);
    let mut out = checked(out, &run, &adapter);
    let _ = writeln!(
        out,
        "--- value ({} turns)\n{:?}",
        req.turns.len(),
        run.value
    );
    let ask = "С какой скоростью мяч с моего балкона ударится о землю и сколько он пролетит за третью секунду?";
    let question = |id: &str| {
        let mut q = chat(id, ChatMode::Explain, "Свободное падение", ask);
        let said = |t: &StoredTurn| ChatHistoryTurn {
            role: t.role,
            text: t.text.clone(),
        };
        // As the page sends it: the first message and the last sixteen turns.
        q.history = vec![said(&turns[0])];
        q.history.extend(turns[turns.len() - 16..].iter().map(said));
        q
    };
    let mut with = question("live-r1");
    if let Some(kept) = run.value.and_then(|text| req.stored(text)) {
        attach(&mut with, &turns, &kept);
    }
    let (with, without) = tokio::join!(
        chat_item("r with the summary", dest, with),
        chat_item("r without it", dest, question("live-r2"))
    );
    out + &with + &without
}

async fn redraw_one(name: &str, dest: &Destination, req: RedrawRequest) -> String {
    let started = Instant::now();
    let adapter = Recorder::new(dest);
    let prepared = prepare_redraw("live-w", Activity::Browsing, &req, dest.clone());
    let request = approved(prepared.expect("a valid redraw request"));
    let run = redraw_run(&adapter, &request, &req, &Cancel::new()).await;
    let out = head(name, REDRAW_PROMPT_VERSION, run.code, started);
    let out = checked(out, &run, &adapter);
    let made = match run.value {
        Some(VisualBlock::Svg { title, svg }) => format!("{title}\n{svg}"),
        Some(VisualBlock::FunctionPlot { title, expr, .. }) => format!("{title}\nplot of {expr}"),
        _ => "nothing".into(),
    };
    out + &format!("--- drawing\n{made}\n")
}

async fn redraw_items(dest: &Destination) -> String {
    let svg = |body: &str| {
        let json = json!({"kind": "svg", "title": "Треугольник", "svg": format!("<svg viewBox='0 0 400 200'>{body}</svg>")});
        parse_visual(&json.to_string(), None).expect("a valid drawing")
    };
    let request = |reply: &str, block, reason| RedrawRequest {
        thread_id: "t-live".into(),
        reply: reply.into(),
        at: reply
            .find('|')
            .map_or(0, |i| reply[..i].encode_utf16().count()),
        block,
        reason,
    };
    let triangle = "В прямоугольном треугольнике катеты a = 3 и b = 4, прямой угол внизу слева.\n\n|\n\nГипотенуза c = 5 лежит напротив прямого угла.";
    let crowded = svg(
        "<path d='M50 150 L250 150 L50 30 Z' fill='none' stroke='currentColor'/><text x='60' y='100' font-size='8'>a = 3</text><text x='62' y='102' font-size='8'>b = 4</text><text x='390' y='100' font-size='8'>c = 5</text>",
    );
    let mirrored = svg(
        "<path d='M50 150 L250 150 L250 30 Z' fill='none' stroke='currentColor'/><text x='20' y='90' font-size='14'>c = 5</text><text x='130' y='170' font-size='14'>b = 4</text><text x='260' y='90' font-size='14'>a = 3</text>",
    );
    let parabola = "График функции y = x^2 - 4 пересекает ось x в точках -2 и 2.\n\n|\n\nВершина лежит в точке (0; -4).";
    let (a, b, c) = tokio::join!(
        redraw_one(
            "w hard to read",
            dest,
            request(triangle, crowded, RedrawReason::HardToRead)
        ),
        redraw_one(
            "w mistake",
            dest,
            request(triangle, mirrored, RedrawReason::Mistake)
        ),
        redraw_one(
            "w missing",
            dest,
            request(parabola, VisualBlock::Failed, RedrawReason::Missing)
        )
    );
    a + &b + &c
}

/// Runs one of the items `a` to `g`, `r`, `t` or `w`; any other letter does nothing.
async fn item(letter: char, dest: &Destination) -> String {
    match letter {
        'a' => {
            let ask = "Почему производная x² равна 2x?";
            let mut req = chat("live-a", ChatMode::Guided, "Производная", ask);
            req.learner = Some(LearnerNote {
                missed: vec![MissedNote {
                    name: "Наклон прямой по двум точкам".into(),
                    question: "Прямая идёт через (1; 2) и (3; 8). Чему равен наклон?".into(),
                    answer: "2/6".into(),
                    why: String::new(),
                }],
                holds: Vec::new(),
            });
            chat_item("a guided", dest, req).await
        }
        'b' => {
            let ask = "Как в формуле s = v·t + a·t²/2 увидеть, что даёт начальная скорость, \
                       а что даёт ускорение?";
            let req = chat("live-b", ChatMode::Explain, "Движение с ускорением", ask);
            chat_item("b explain", dest, req).await
        }
        'c' => {
            let ask = "Welcher Artikel: Mädchen, Löffel, Sonne? Erklär auf Russisch";
            let req = chat("live-c", ChatMode::Explain, "Немецкий", ask);
            chat_item("c german", dest, req).await
        }
        'd' => label_item(dest).await,
        'e' => goal_item(dest).await,
        'f' => practice_item(dest).await,
        'g' => {
            // An English interface, a Russian conversation: the button must not turn it English.
            let mut r = chat("g-1", ChatMode::Explain, "Парабола", "Simpler");
            r.ui_locale = "en".into();
            r.by_button = true;
            let turn = |role, text: &str| ChatHistoryTurn {
                role,
                text: text.into(),
            };
            r.history = vec![
                turn(ChatRole::Learner, "Как работает квадратичная функция?"),
                turn(
                    ChatRole::Tutor,
                    "Она возводит число в квадрат. График: парабола.",
                ),
            ];
            chat_item("g: a button in another language", dest, r).await
        }
        'r' => recap_item(dest).await,
        't' => tone_items(dest).await,
        'w' => redraw_items(dest).await,
        _ => String::new(),
    }
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let model = args.next().unwrap_or_else(|| "haiku".into());
    let items = args.next().unwrap_or_else(|| "abcdefg".into());
    let env: Vec<(String, String)> = std::env::vars().collect();
    let Some(program) = find_in_path("claude", &env) else {
        println!("claude: not installed");
        return;
    };
    let dest = Destination {
        provider: ProviderKind::ClaudeCli,
        endpoint: program.display().to_string(),
        model: model.clone(),
        args: Vec::new(),
        effort: None,
    };
    println!("model: {model}, items: {items}");
    let run = |c: char| {
        let (dest, wanted) = (dest.clone(), items.contains(c));
        async move {
            if wanted {
                item(c, &dest).await
            } else {
                String::new()
            }
        }
    };
    let (a, b, c, d, e, f, g, r, t, w) = tokio::join!(
        run('a'),
        run('b'),
        run('c'),
        run('d'),
        run('e'),
        run('f'),
        run('g'),
        run('r'),
        run('t'),
        run('w')
    );
    print!("{a}{b}{c}{d}{e}{f}{g}{r}{t}{w}");
}
