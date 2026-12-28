//! User interface. The server sends only the empty page: data come from the phone
//! first (so that it works without network) and then from the server.

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

use crate::api::{create_profile, delete_session, get_data, save_plan, save_session};
use crate::device;
use crate::model::{
    Bar, BarKind, CATALOG, Grip, Data, Equipment, Feel, Info, KG, LONG_BREAK_DAYS, PLATE_SIZES, Plan, Plates, Rating,
    Session, SetRecord, TEMPLATES, clock, find_bar, info, kg, load, minutes, most, ratable, rate, seconds_left, step_load,
    suggestions,
};

const DAY: i64 = 86_400;

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="it">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"/>
                <title>"Gym"</title>
                <link rel="manifest" href="/manifest.webmanifest"/>
                <link rel="icon" href="/icon.svg" type="image/svg+xml"/>
                <link rel="apple-touch-icon" href="/apple-touch-icon.png"/>
                <meta name="mobile-web-app-capable" content="yes"/>
                <meta name="color-scheme" content="light dark"/>
                <link rel="stylesheet" href="/pkg/gym.css"/>
                <script src="/device.js"></script>
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

// ---------------------------------------------------------------------------
// Shared state

/// The session in progress, kept on the phone at every change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Active {
    /// Name of the workout ("A").
    workout: String,
    started_at: i64,
    light: bool,
    /// Warm-up exercises already done.
    warmup: Vec<bool>,
    warmed_up: bool,
    sets: Vec<SetRecord>,
    /// The set to do now; `sets.len()` when all are over.
    position: usize,
    /// End of the pause in progress (Unix time, milliseconds).
    rest_until: Option<i64>,
    alarm_done: bool,
    /// How the exercises felt, for those rated.
    #[serde(default)]
    feel: Vec<Feel>,
}

/// Suggestions refused since the session `after`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Declined {
    after: String,
    about: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Workout,
    History,
    Progress,
    Routine,
    Gear,
}

#[derive(Clone, Copy)]
struct Ctx {
    data: RwSignal<Option<Data>>,
    active: RwSignal<Option<Active>>,
    /// Finished sessions not yet on the server.
    outbox: RwSignal<Vec<Session>>,
    declined: RwSignal<Declined>,
    tab: RwSignal<Tab>,
    message: RwSignal<Option<String>>,
    /// Current time in milliseconds, for the timer.
    now: RwSignal<i64>,
    syncing: RwSignal<bool>,
    /// Who is training on this phone (0: not chosen yet).
    profile: RwSignal<i64>,
    /// Showing the list of people, to change.
    choosing: RwSignal<bool>,
}

impl Ctx {
    fn new() -> Self {
        Ctx {
            data: RwSignal::new(None),
            active: RwSignal::new(None),
            outbox: RwSignal::new(vec![]),
            declined: RwSignal::new(Declined::default()),
            tab: RwSignal::new(Tab::Workout),
            message: RwSignal::new(None),
            now: RwSignal::new(0),
            syncing: RwSignal::new(false),
            profile: RwSignal::new(0),
            choosing: RwSignal::new(false),
        }
    }

    /// Sends what is waiting on the phone, then reloads from the server.
    fn sync(self) {
        if self.syncing.get_untracked() {
            return;
        }
        self.syncing.set(true);
        spawn_local(async move {
            for session in self.outbox.get_untracked() {
                if save_session(session.clone()).await.is_err() {
                    break;
                }
                // rated again meanwhile: the new version still has to go
                self.outbox.update(|all| all.retain(|s| *s != session));
                device::write("outbox", &self.outbox.get_untracked());
            }
            let profile = self.profile.get_untracked();
            match get_data(profile).await {
                // changed person meanwhile: the next sync is for them
                Ok(_) if self.profile.get_untracked() != profile => {}
                Ok(mut data) => {
                    if data.profile != profile {
                        // removed, or never chosen
                        self.profile.set(data.profile);
                        device::write("profile", &data.profile);
                    }
                    let waiting: Vec<_> =
                        self.outbox.get_untracked().into_iter().filter(|s| s.profile == data.profile).collect();
                    data.sessions.retain(|s| waiting.iter().all(|w| w.id != s.id));
                    data.sessions.extend(waiting);
                    data.sessions.sort_by_key(|s| -s.started_at);
                    self.set_data(data);
                }
                // never opened before with the server reachable
                Err(_) if self.data.with_untracked(Option::is_none) => {
                    self.message.set(Some("Server non raggiungibile: riprovo da solo.".into()));
                }
                Err(_) => {}
            }
            self.syncing.set(false);
        });
    }

    fn set_data(self, data: Data) {
        device::write("data", &data);
        if self.data.with_untracked(|old| old.as_ref() != Some(&data)) {
            self.data.set(Some(data));
        }
        if self.message.with_untracked(|m| m.as_ref().is_some_and(|m| m.starts_with("Server"))) {
            self.message.set(None);
        }
    }

    /// Who trains on this phone from now on.
    fn choose(self, profile: i64) {
        self.choosing.set(false);
        if profile == self.profile.get_untracked() {
            return;
        }
        self.profile.set(profile);
        device::write("profile", &profile);
        self.data.set(None);
        self.tab.set(Tab::Workout);
        self.syncing.set(false);
        self.sync();
    }

    /// Changes the routine, on the server first.
    fn change_plan(self, plan: Plan) {
        let profile = self.profile.get_untracked();
        spawn_local(async move {
            match save_plan(profile, plan.clone()).await {
                Ok(()) => {
                    if let Some(mut data) = self.data.get_untracked() {
                        data.plan = plan;
                        self.set_data(data);
                    }
                }
                Err(_) => self.message.set(Some(
                    "Scheda non salvata: per cambiarla serve il collegamento al server.".into(),
                )),
            }
        });
    }

    fn start(self, workout: usize, light: bool) {
        let Some(data) = self.data.get_untracked() else { return };
        let plan = if light { data.plan.light() } else { data.plan };
        self.active.set(Some(Active {
            workout: plan.workouts[workout].name.clone(),
            started_at: device::now() / 1000,
            light,
            warmup: vec![false; plan.warmup.len()],
            warmed_up: plan.warmup.is_empty(),
            sets: plan.records(workout),
            position: 0,
            rest_until: None,
            alarm_done: false,
            feel: vec![],
        }));
    }

    fn edit(self, f: impl FnOnce(&mut Active)) {
        self.active.update(|a| {
            if let Some(a) = a {
                f(a);
            }
        });
    }

    /// Records the current set (`None`: skipped) and goes on, with its pause if done.
    fn advance(self, reps: Option<u32>) {
        self.edit(|a| {
            let Some(set) = a.sets.get_mut(a.position) else { return };
            set.reps = reps;
            set.at = reps.map(|_| device::now() / 1000);
            let rest = set.rest;
            a.position += 1;
            if a.position < a.sets.len() && rest > 0 && reps.is_some() {
                let now = device::now();
                self.now.set(now);
                a.rest_until = Some(now + i64::from(rest) * 1000);
                a.alarm_done = false;
            }
        });
    }

    /// Ends the session in progress and keeps it.
    fn finish(self) {
        let Some(active) = self.active.get_untracked() else { return };
        let profile = self.profile.get_untracked();
        let session = Session {
            id: format!("{profile}-{}", active.started_at),
            profile,
            workout: active.workout,
            started_at: active.started_at,
            ended_at: device::now() / 1000,
            light: active.light,
            sets: active.sets,
            feel: active.feel,
        };
        self.outbox.update(|all| all.push(session.clone()));
        device::write("outbox", &self.outbox.get_untracked());
        if let Some(mut data) = self.data.get_untracked() {
            data.sessions.insert(0, session);
            self.set_data(data);
        }
        self.active.set(None);
        self.sync();
    }

    /// Rates an exercise of a session already saved, also without network: the session
    /// is sent again.
    fn rate_past(self, id: &str, exercise: &str, rating: Rating) {
        let Some(mut data) = self.data.get_untracked() else { return };
        let Some(session) = data.sessions.iter_mut().find(|s| s.id == id) else { return };
        rate(&mut session.feel, exercise, rating);
        let session = session.clone();
        self.outbox.update(|all| {
            all.retain(|s| s.id != id);
            all.push(session);
        });
        device::write("outbox", &self.outbox.get_untracked());
        self.set_data(data);
        self.sync();
    }

    fn decline(self, about: &str) {
        let last = self.last_session();
        self.declined.update(|d| {
            if d.after != last {
                *d = Declined { after: last, about: vec![] };
            }
            d.about.push(about.into());
        });
        device::write("declined", &self.declined.get_untracked());
    }

    fn last_session(self) -> String {
        self.data.with(|d| {
            d.as_ref().and_then(|d| d.sessions.first()).map(|s| s.id.clone()).unwrap_or_default()
        })
    }
}

fn ctx() -> Ctx {
    expect_context()
}

#[component]
pub fn App() -> impl IntoView {
    let ctx = Ctx::new();
    provide_context(ctx);

    // only in the browser: what is on the phone, then the server
    let loaded = StoredValue::new(false);
    Effect::new(move || {
        let profile = device::read("profile").unwrap_or(0);
        ctx.profile.set(profile);
        // what was kept is of the person on this phone, or of nobody
        ctx.data.set(device::read::<Data>("data").filter(|d| d.profile == profile && profile != 0));
        ctx.active.set(device::read::<Option<Active>>("active").flatten());
        ctx.outbox.set(device::read("outbox").unwrap_or_default());
        ctx.declined.set(device::read("declined").unwrap_or_default());
        loaded.set_value(true);
        ctx.sync();
        device::save_for_offline();

        set_interval(
            move || {
                let now = device::now();
                let Some(resting) = ctx.active.with_untracked(|a| a.as_ref().map(|a| {
                    a.rest_until.map(|until| (until, a.alarm_done))
                })) else { return };
                ctx.now.set(now);
                let Some((until, alarm_done)) = resting else { return };
                if now >= until && !alarm_done {
                    device::alarm();
                    ctx.edit(|a| a.alarm_done = true);
                }
            },
            Duration::from_millis(250),
        );
        set_interval(
            move || {
                if ctx.data.with_untracked(Option::is_none) || !ctx.outbox.with_untracked(Vec::is_empty) {
                    ctx.sync();
                }
            },
            Duration::from_secs(20),
        );
    });
    Effect::new(move || {
        ctx.active.with(|a| {
            if loaded.get_value() {
                device::write("active", a);
                device::keep_awake(a.is_some());
            }
        });
    });

    let nobody = Memo::new(move |_| ctx.data.with(|d| d.as_ref().is_some_and(|d| d.profile == 0)));
    let tab_button = move |tab: Tab, name: &'static str| {
        view! {
            <button
                class:selected=move || ctx.tab.get() == tab
                aria-current=move || (ctx.tab.get() == tab).then_some("page")
                on:click=move |_| ctx.tab.set(tab)
            >
                {name}
            </button>
        }
    };
    view! {
        <main>
            {move || ctx.message.get().map(|text| view! {
                <div class="message" role="alert">
                    <span>{text}</span>
                    <button class="plain" on:click=move |_| ctx.message.set(None)>"Chiudi"</button>
                </div>
            })}
            {move || {
                let who = ctx.data.with(|d| d.as_ref().map(|d| (d.profile, d.profiles.clone())));
                match who {
                    Some((0, _)) => return view! { <Who/> }.into_any(),
                    _ if ctx.choosing.get() => return view! { <Who/> }.into_any(),
                    Some((id, profiles)) => {
                        let name = profiles.into_iter().find(|p| p.id == id).map(|p| p.name);
                        Some(view! {
                            <p class="who">
                                <span>{name}<span class="version">{format!("v{}", crate::VERSION)}</span></span>
                                <button
                                    class="plain"
                                    disabled=move || ctx.active.with(Option::is_some)
                                    on:click=move |_| ctx.choosing.set(true)
                                >"cambia"</button>
                            </p>
                        })
                    }
                    _ => None,
                }
                .into_any()
            }}
            {move || {
                // the pages start again when the data change, but not the history: there a
                // session being rated must stay open
                if ctx.tab.get() != Tab::History {
                    ctx.data.track();
                }
                match ctx.tab.get() {
                    _ if ctx.choosing.get() || nobody.get() => ().into_any(),
                    Tab::Workout => view! { <Workout/> }.into_any(),
                    Tab::History => view! { <History/> }.into_any(),
                    Tab::Progress => view! { <Progress/> }.into_any(),
                    Tab::Routine => view! { <Routine/> }.into_any(),
                    Tab::Gear => view! { <GearPage/> }.into_any(),
                }
            }}
        </main>
        <nav>
            {tab_button(Tab::Workout, "Allenamento")}
            {tab_button(Tab::History, "Storico")}
            {tab_button(Tab::Progress, "Progressi")}
            {tab_button(Tab::Routine, "Scheda")}
            {tab_button(Tab::Gear, "Attrezzi")}
        </nav>
    }
}

// ---------------------------------------------------------------------------
// Who trains

/// "Chi si allena?": the people, and a new one.
#[component]
fn Who() -> impl IntoView {
    let ctx = ctx();
    let profiles = ctx.data.with_untracked(|d| d.as_ref().map(|d| d.profiles.clone()).unwrap_or_default());
    let current = ctx.profile.get_untracked();
    let adding = RwSignal::new(profiles.is_empty());
    let name = RwSignal::new(String::new());
    let template = RwSignal::new(TEMPLATES[0].0);
    let add = move || {
        let (name, template) = (name.get_untracked(), template.get_untracked().to_string());
        spawn_local(async move {
            match create_profile(name, template).await {
                Ok(id) => ctx.choose(id),
                Err(ServerFnError::ServerError(text)) => ctx.message.set(Some(text)),
                Err(_) => ctx.message.set(Some("Non aggiunto: serve il collegamento al server.".into())),
            }
        });
    };
    view! {
        <h1>"Chi si allena?" <span class="version">{format!("v{}", crate::VERSION)}</span></h1>
        <p class="quiet">"Ognuno ha la sua scheda, il suo storico e i suoi progressi. Il telefono se lo ricorda."</p>
        <div class="people">
            {profiles.into_iter().map(|p| view! {
                <button class:selected=p.id == current on:click=move |_| ctx.choose(p.id)>{p.name}</button>
            }).collect_view()}
        </div>
        {move || if adding.get() {
            view! {
                <section class="card">
                    <h2>"Nuova persona"</h2>
                    <label class="field">
                        "Nome"
                        <input
                            type="text"
                            autocomplete="off"
                            prop:value=move || name.get()
                            on:input=move |e| name.set(event_target_value(&e))
                        />
                    </label>
                    <p class="label">"Scheda di partenza"</p>
                    {TEMPLATES.map(|(id, title, about)| view! {
                        <label class="choice">
                            <input
                                type="radio"
                                name="template"
                                prop:checked=move || template.get() == id
                                on:change=move |_| template.set(id)
                            />
                            <span><strong>{title}</strong><br/><span class="quiet small">{about}</span></span>
                        </label>
                    }).collect_view()}
                    <p class="quiet small">"Pesi e ripetizioni si sistemano poi nella Scheda; nelle prime sedute l'app li aggiusta da sola."</p>
                    <button
                        class="primary big"
                        disabled=move || name.with(|n| n.trim().is_empty())
                        on:click=move |_| add()
                    >"Aggiungi"</button>
                </section>
            }.into_any()
        } else {
            view! {
                <button class="plain" on:click=move |_| adding.set(true)>"+ Aggiungi una persona"</button>
            }.into_any()
        }}
        {(current != 0).then(|| view! {
            <button class="plain" on:click=move |_| ctx.choosing.set(false)>"Annulla"</button>
        })}
    }
}

// ---------------------------------------------------------------------------
// Pieces used in several pages

/// "10 + 5 + 5", or a warning if the plates are not enough.
fn plates_text(plates: &[Plates], bar: &Bar, side: u32) -> String {
    match load(plates, bar.sleeve, side) {
        Some(on) if on.is_empty() => "solo bilanciere".into(),
        Some(on) => on.into_iter().map(kg).collect::<Vec<_>>().join(" + "),
        None => "non ci sta: dischi o spazio sul bilanciere non bastano".into(),
    }
}

/// − value +
#[component]
fn Stepper(
    label: String,
    #[prop(into)] value: Signal<String>,
    change: impl Fn(bool) + Copy + Send + 'static,
) -> impl IntoView {
    view! {
        <div class="stepper" role="group" aria-label=label.clone()>
            <button aria-label=format!("{label}: meno") on:click=move |_| change(false)>"−"</button>
            <span>{value}</span>
            <button aria-label=format!("{label}: più") on:click=move |_| change(true)>"+"</button>
        </div>
    }
}

fn volume_text(bars: &[Bar], session: &Session) -> String {
    format!("{} kg sollevati", session.volume(bars) / u64::from(KG))
}

/// Sets of an exercise in a session: "5×38, 5×48, 5×58 kg".
fn sets_text(bars: &[Bar], session: &Session, exercise: &str) -> String {
    let info = info(exercise);
    let done: Vec<_> = session
        .sets
        .iter()
        .filter(|s| s.exercise == exercise)
        .filter_map(|s| {
            let reps = s.reps?;
            Some(match info.equipment {
                Equipment::Bar(_) => format!("{reps}×{}", kg(info.total(bars, s.load))),
                Equipment::Dumbbells | Equipment::Dumbbell => format!("{reps}×{}", kg(s.load)),
                Equipment::Body if s.load == 0 => reps.to_string(),
                Equipment::Body => format!("{reps}×+{}", kg(s.load)),
            })
        })
        .collect();
    match info.equipment {
        _ if done.is_empty() => "–".into(),
        Equipment::Body => format!("{} ripetizioni", done.join(", ")),
        Equipment::Dumbbells | Equipment::Dumbbell => format!("{} kg per manubrio", done.join(", ")),
        Equipment::Bar(_) => format!("{} kg", done.join(", ")),
    }
}

/// "10 + 5 + 5 per lato", "manubri da 12 kg", "corpo libero"
fn load_text(plates: &[Plates], bars: &[Bar], info: &Info, load: u32) -> String {
    match info.equipment {
        Equipment::Bar(id) => {
            let bar = find_bar(bars, id);
            if bar.weight == 0 {
                let kind = if id == Grip::Heavy { " dritto" } else { "" };
                return format!("Manca un bilanciere{kind}: aggiungilo in Attrezzi.");
            }
            format!("{} per lato · {}", plates_text(plates, &bar, load), bar.name().to_lowercase())
        }
        _ => info.weight(bars, load),
    }
}

/// The weight with its unit, big: "58 kg", "12 kg", "+2 kg", "corpo libero".
fn hero_weight(bars: &[Bar], info: &Info, load: u32) -> String {
    match info.equipment {
        Equipment::Bar(_) => format!("{} kg", kg(info.total(bars, load))),
        Equipment::Dumbbells | Equipment::Dumbbell => format!("{} kg", kg(load)),
        Equipment::Body => info.weight(bars, load),
    }
}

fn load_label(info: &Info) -> &'static str {
    match info.equipment {
        Equipment::Bar(_) => "Kg per lato",
        Equipment::Dumbbells | Equipment::Dumbbell => "Kg per manubrio",
        Equipment::Body => "Zavorra kg",
    }
}

// ---------------------------------------------------------------------------
// Workout

#[component]
fn Workout() -> impl IntoView {
    let ctx = ctx();
    #[derive(Clone, Copy, PartialEq)]
    enum Step {
        Loading,
        Idle,
        Warmup,
        Rest,
        Set(usize),
        Over,
    }
    let step = Memo::new(move |_| {
        ctx.active.with(|a| match a {
            None if ctx.data.with(Option::is_none) => Step::Loading,
            None => Step::Idle,
            Some(a) if !a.warmed_up => Step::Warmup,
            Some(a) if a.rest_until.is_some() => Step::Rest,
            Some(a) if a.position < a.sets.len() => Step::Set(a.position),
            Some(_) => Step::Over,
        })
    });
    let in_session = move || !matches!(step.get(), Step::Loading | Step::Idle);
    view! {
        <Show when=in_session><SessionClock/></Show>
        {move || match step.get() {
        Step::Loading => view! { <p class="quiet">"Carico…"</p> }.into_any(),
        Step::Idle => view! { <Idle/> }.into_any(),
        Step::Warmup => view! { <Warmup/> }.into_any(),
        Step::Rest => view! { <Rest/> }.into_any(),
        Step::Set(position) => view! { <CurrentSet position/> }.into_any(),
        Step::Over => view! { <Over/> }.into_any(),
        }}
    }
}

/// During a session: time since the start, and about how much is left.
#[component]
fn SessionClock() -> impl IntoView {
    let ctx = ctx();
    // (seconds since the start, estimated seconds left)
    let times = Memo::new(move |_| {
        let now = ctx.now.get();
        ctx.active.with(|a| {
            let a = a.as_ref()?;
            let elapsed = (now / 1000 - a.started_at).max(0);
            let resting = a.rest_until.map_or(0, |until| ((until - now) / 1000).max(0));
            let left = i64::from(seconds_left(&a.sets, a.position, a.warmed_up)) + resting;
            Some((elapsed, left))
        })
    });
    view! {
        <div class="session-clock" role="status">
            <p>
                <span>{move || times.get().map(|(elapsed, _)| clock(elapsed))}</span>
                <span class="quiet">{move || times.get().map(|(_, left)| match left {
                    0 => "alla fine".to_string(),
                    left if left < 60 => "manca meno di un minuto".to_string(),
                    left => format!("mancano circa {} min", (left + 59) / 60),
                })}</span>
            </p>
            <progress
                max="1000"
                value=move || times.get().map_or(0, |(elapsed, left)| 1000 * elapsed / (elapsed + left).max(1))
            ></progress>
        </div>
    }
}

/// Before starting: the next workout, the suggestions, and the start button.
#[component]
fn Idle() -> impl IntoView {
    let ctx = ctx();
    let days = move || {
        let last = ctx.data.with(|d| d.as_ref()?.sessions.first().map(|s| s.started_at))?;
        Some((device::now() / 1000 - last) / DAY)
    };
    let next = ctx.data.with_untracked(|d| d.as_ref().map_or(0, |d| d.plan.next_workout(&d.sessions)));
    let chosen = RwSignal::new(next);
    let found = move || {
        let last = ctx.last_session();
        let declined = ctx.declined.with(|d| if d.after == last { d.about.clone() } else { vec![] });
        ctx.data.with(|d| {
            d.as_ref().map(|d| suggestions(&d.plan, &d.sessions, &declined)).unwrap_or_default()
        })
    };
    let preview = move || {
        ctx.data.with(|d| {
            let plan = &d.as_ref()?.plan;
            let workout = plan.workouts.get(chosen.get())?;
            let lines: Vec<_> = workout
                .blocks
                .iter()
                .map(|block| {
                    let each: Vec<_> = block
                        .iter()
                        .map(|s| format!("{} {}×{}", s.info().name, s.sets, s.info().reps_text(s.reps)))
                        .collect();
                    each.join(" + ")
                })
                .collect();
            Some((workout.name.clone(), minutes(&plan.records(chosen.get())), lines, plan.workouts.len()))
        })
    };
    view! {
        <h1>"Allenamento"</h1>
        <p class="quiet">
            {move || match days() {
                None => "Nessun allenamento registrato: questo sarà il primo.".to_string(),
                Some(0) => "Ultimo allenamento: nelle ultime 24 ore.".into(),
                Some(1) => "Ultimo allenamento: 1 giorno fa.".into(),
                Some(n) => format!("Ultimo allenamento: {n} giorni fa."),
            }}
        </p>
        {move || preview().map(|(name, minutes, lines, count)| view! {
            <section class="card">
                <h2>{format!("Seduta {name}")}<span class="quiet">{format!(" · circa {minutes} min")}</span></h2>
                <ul class="plain-list">
                    {lines.into_iter().map(|l| view! { <li>{l}</li> }).collect_view()}
                </ul>
                {(count > 1).then(|| view! {
                    <button class="plain" on:click=move |_| chosen.update(|c| *c = (*c + 1) % count)>
                        {if chosen.get_untracked() == next { "Fai l'altra seduta" } else { "Torna alla seduta prevista" }}
                    </button>
                })}
            </section>
        })}
        {move || days().is_some_and(|n| n >= LONG_BREAK_DAYS).then(|| view! {
            <section class="card">
                <h2>"Riprendi con calma"</h2>
                <p>"Dopo una pausa lunga conviene una seduta con circa il 10% in meno. Non cambia la scheda."</p>
                <button on:click=move |_| ctx.start(chosen.get_untracked(), true)>"Inizia più leggero"</button>
            </section>
        })}
        <button class="primary big" on:click=move |_| ctx.start(chosen.get_untracked(), false)>
            "Inizia allenamento"
        </button>
        {move || {
            let found = found();
            (!found.is_empty()).then(|| view! {
                <h2>"Proposte"</h2>
                {found.into_iter().map(|s| {
                    let plan = s.plan.clone();
                    let key = s.key.clone();
                    view! {
                        <section class="card suggestion">
                            <h3>{s.title}</h3>
                            <p class="change">{s.change}</p>
                            <p class="quiet">{s.reason}</p>
                            {s.buy.map(|size| view! {
                                <p>{format!("Da comprare prima: 2 dischi da {} kg.", kg(size))}</p>
                            })}
                            <div class="buttons">
                                <button on:click=move |_| ctx.decline(&key)>"Non ora"</button>
                                <button class="primary" on:click=move |_| ctx.change_plan(plan.clone())>
                                    {if s.buy.is_some() { "Comprati, accetta" } else { "Accetta" }}
                                </button>
                            </div>
                        </section>
                    }
                }).collect_view()}
            })
        }}
    }
}

/// Under every step of a session: ending it before, or throwing it away.
#[component]
fn EndButtons() -> impl IntoView {
    let ctx = ctx();
    view! {
        <div class="buttons end">
            <button class="plain" on:click=move |_| {
                if device::ask("Buttare via questo allenamento senza salvarlo?") { ctx.active.set(None) }
            }>"Annulla"</button>
            <button class="plain" on:click=move |_| {
                if device::ask("Terminare qui e salvare quello che hai fatto?") { ctx.finish() }
            }>"Termina qui"</button>
        </div>
    }
}

#[component]
fn Warmup() -> impl IntoView {
    let ctx = ctx();
    let names = ctx.data.with_untracked(|d| d.as_ref().map(|d| d.plan.warmup.clone()).unwrap_or_default());
    view! {
        <h1>"Riscaldamento"</h1>
        <section class="card">
            {names.into_iter().enumerate().map(|(i, name)| view! {
                <label class="check">
                    <input
                        type="checkbox"
                        prop:checked=move || ctx.active.with(|a| {
                            a.as_ref().and_then(|a| a.warmup.get(i).copied()).unwrap_or(false)
                        })
                        on:change=move |e| {
                            let on = event_target_checked(&e);
                            ctx.edit(|a| if let Some(w) = a.warmup.get_mut(i) { *w = on });
                        }
                    />
                    {name}
                </label>
            }).collect_view()}
        </section>
        <button class="primary big" on:click=move |_| ctx.edit(|a| a.warmed_up = true)>
            "Passa ai pesi"
        </button>
        <EndButtons/>
    }
}

/// Undoes the last step: back to the set before.
fn back(ctx: Ctx) {
    ctx.edit(|a| {
        a.rest_until = None;
        a.position = a.position.saturating_sub(1);
        if let Some(set) = a.sets.get_mut(a.position) {
            set.reps = None;
            set.at = None;
        }
    });
}

/// "Squat · serie 2 di 3", "Squat · riscaldamento 1 di 2"
fn set_position(sets: &[SetRecord], position: usize) -> String {
    let set = &sets[position];
    let same: Vec<_> = (0..sets.len())
        .filter(|&i| sets[i].exercise == set.exercise && sets[i].ramp == set.ramp)
        .collect();
    let n = same.iter().position(|&i| i == position).unwrap_or(0) + 1;
    let kind = if set.ramp { "riscaldamento" } else { "serie" };
    format!("{kind} {n} di {}", same.len())
}

/// The plates and barbells of the house.
fn gear_now(ctx: Ctx) -> (Vec<Plates>, Vec<Bar>) {
    ctx.data.with_untracked(|d| d.as_ref().map(|d| (d.plan.plates.clone(), d.plan.bars.clone())).unwrap_or_default())
}

#[component]
fn CurrentSet(position: usize) -> impl IntoView {
    let ctx = ctx();
    let Some(active) = ctx.active.get_untracked() else { return ().into_any() };
    let set = active.sets[position].clone();
    let info = info(&set.exercise);
    let gear = StoredValue::new(gear_now(ctx));
    let done = active.sets.iter().filter(|s| s.reps.is_some()).count();
    let next = active.sets.get(position + 1).map(|n| {
        let rest = if set.rest > 0 { format!("pausa {}, poi ", clock(set.rest.into())) } else { String::new() };
        format!("Dopo: {rest}{}", gear.with_value(|(_, bars)| crate::model::info(&n.exercise).describe(bars, n.target_reps, n.load)))
    });

    let reps = RwSignal::new(set.target_reps);
    let load = move || {
        ctx.active.with(|a| a.as_ref().and_then(|a| a.sets.get(position)).map_or(0, |s| s.load))
    };
    let change_load = move |up| {
        ctx.edit(|a| {
            let set = &mut a.sets[position];
            set.load = gear.with_value(|(p, bars)| step_load(p, bars, &set.exercise, set.load, up));
        });
    };
    view! {
        <p class="quiet">
            {format!(
                "Seduta {}{} · {done} serie fatte su {}",
                active.workout,
                if active.light { " leggera" } else { "" },
                active.sets.len(),
            )}
        </p>
        <h1 class="exercise">{info.name}</h1>
        <p class="quiet">{set_position(&active.sets, position)}</p>
        <p class="hero">
            {move || reps.get()}<small>{if info.per_leg { " per gamba" } else { "" }}</small>
            "×"{move || gear.with_value(|(_, bars)| hero_weight(bars, info, load()))}
        </p>
        <section class="card">
            <p class="plates">{move || gear.with_value(|(p, bars)| load_text(p, bars, info, load()))}</p>
            <p class="quiet">{info.how}</p>
        </section>
        <div class="row">
            <span>"Ripetizioni fatte"</span>
            <Stepper
                label="Ripetizioni".to_string()
                value=Signal::derive(move || reps.get().to_string())
                change=move |up| reps.update(|r| *r = if up { *r + 1 } else { r.saturating_sub(1) })
            />
        </div>
        <div class="row">
            <span>{load_label(info)}</span>
            <Stepper
                label=load_label(info).to_string()
                value=Signal::derive(move || kg(load()))
                change=change_load
            />
        </div>
        <button class="primary big" on:click=move |_| ctx.advance(Some(reps.get_untracked()))>"Fatto"</button>
        <p class="quiet center">{next}</p>
        <div class="buttons">
            <button disabled=position == 0 on:click=move |_| back(ctx)>"Indietro"</button>
            <button on:click=move |_| ctx.advance(None)>"Salta"</button>
        </div>
        <EndButtons/>
    }
    .into_any()
}

#[component]
fn Rest() -> impl IntoView {
    let ctx = ctx();
    let Some(active) = ctx.active.get_untracked() else { return ().into_any() };
    let (plates, bars) = gear_now(ctx);
    let next = active.sets.get(active.position).cloned();
    // seconds left, rounded up; negative after the end
    let left = Memo::new(move |_| {
        let until = ctx.active.with(|a| a.as_ref().and_then(|a| a.rest_until)).unwrap_or(0);
        -(ctx.now.get() - until).div_euclid(1000)
    });
    view! {
        <h1>{move || if left.get() > 0 { "Pausa" } else { "Pausa finita" }}</h1>
        <p class="hero timer" class:over=move || left.get() <= 0 role="timer">
            {move || {
                let left = left.get();
                if left > 0 { clock(left) } else { format!("+{}", clock(-left)) }
            }}
        </p>
        {next.map(|n| {
            let info = info(&n.exercise);
            view! {
                <section class="card">
                    <p class="quiet">{format!("Ora: {}", set_position(&active.sets, active.position))}</p>
                    <h2>{info.describe(&bars, n.target_reps, n.load)}</h2>
                    <p class="plates">{load_text(&plates, &bars, info, n.load)}</p>
                </section>
            }
        })}
        {just_finished(&active).map(|exercise| view! { <HowItFelt exercise/> })}
        <button class="primary big" on:click=move |_| ctx.edit(|a| a.rest_until = None)>"Riprendi"</button>
        <div class="buttons">
            <button on:click=move |_| back(ctx)>"Indietro"</button>
            <button on:click=move |_| ctx.edit(|a| {
                // after the end, 30 seconds from now
                let from = a.rest_until.unwrap_or(0).max(device::now());
                a.rest_until = Some(from + 30_000);
                a.alarm_done = false;
            })>"+30 secondi"</button>
        </div>
        <EndButtons/>
    }
    .into_any()
}

/// The three answers to "how did it feel?".
#[component]
fn Ratings(name: &'static str, rated: Signal<Option<Rating>>, rate: impl Fn(Rating) + Copy + 'static) -> impl IntoView {
    view! {
        <p class="quiet small">"Quante ripetizioni avresti potuto fare ancora, nell'ultima serie?"</p>
        <div class="ratings" role="group" aria-label=format!("Com'è andato {name}")>
            {Rating::ALL.map(|r| view! {
                <button
                    class:selected=move || rated.get() == Some(r)
                    aria-pressed=move || (rated.get() == Some(r)).to_string()
                    on:click=move |_| rate(r)
                >
                    {r.label()}
                    <small>{r.reserve()}</small>
                </button>
            }).collect_view()}
        </div>
    }
}

/// During a session: how did `exercise` feel?
#[component]
fn HowItFelt(exercise: String) -> impl IntoView {
    let ctx = ctx();
    let name = info(&exercise).name;
    let exercise = StoredValue::new(exercise);
    let rated = Signal::derive(move || {
        ctx.active.with(|a| {
            let a = a.as_ref()?;
            exercise.with_value(|e| a.feel.iter().find(|f| f.exercise == *e).map(|f| f.rating))
        })
    });
    view! {
        <section class="card feel">
            <h2>{format!("Com'è andato {name}?")}</h2>
            <Ratings name rated rate=move |r| ctx.edit(|a| exercise.with_value(|e| rate(&mut a.feel, e, r)))/>
        </section>
    }
}

/// The exercise whose last set has just been done.
fn just_finished(a: &Active) -> Option<String> {
    let set = a.sets.get(a.position.checked_sub(1)?)?;
    let last = a.sets[a.position..].iter().all(|s| s.exercise != set.exercise);
    (last && !set.ramp && set.reps.is_some()).then(|| set.exercise.clone())
}

#[component]
fn Over() -> impl IntoView {
    let ctx = ctx();
    let done = ctx.active.with_untracked(|a| {
        a.as_ref().map(|a| (a.sets.iter().filter(|s| s.reps.is_some()).count(), a.sets.len()))
    });
    // decided once, so that a card stays there after the answer, to change it
    let unrated: Vec<String> = ctx.active.with_untracked(|a| {
        let Some(a) = a else { return vec![] };
        let rated = |e: &str| a.feel.iter().any(|f| f.exercise == e);
        ratable(&a.sets).into_iter().filter(|e| !rated(e)).map(String::from).collect()
    });
    view! {
        <h1>"Allenamento finito"</h1>
        <p>{done.map(|(done, all)| format!("{done} serie fatte su {all}."))}</p>
        {unrated.into_iter().map(|exercise| view! { <HowItFelt exercise/> }).collect_view()}
        <button class="primary big" on:click=move |_| ctx.finish()>"Salva"</button>
        <div class="buttons"><button on:click=move |_| back(ctx)>"Indietro"</button></div>
    }
}

// ---------------------------------------------------------------------------
// History

#[component]
fn History() -> impl IntoView {
    let ctx = ctx();
    let delete = move |id: String| {
        if !device::ask("Eliminare questo allenamento dallo storico?") {
            return;
        }
        spawn_local(async move {
            if delete_session(id.clone()).await.is_err() {
                ctx.message.set(Some("Non eliminato: serve il collegamento al server.".into()));
                return;
            }
            ctx.outbox.update(|all| all.retain(|s| s.id != id));
            device::write("outbox", &ctx.outbox.get_untracked());
            if let Some(mut data) = ctx.data.get_untracked() {
                data.sessions.retain(|s| s.id != id);
                ctx.set_data(data);
            }
        });
    };
    let empty = Memo::new(move |_| ctx.data.with(|d| d.as_ref().is_none_or(|d| d.sessions.is_empty())));
    let bars = Memo::new(move |_| ctx.data.with(|d| d.as_ref().map(|d| d.plan.bars.clone()).unwrap_or_default()));
    view! {
        <h1>"Storico"</h1>
        {move || {
            if empty.get() {
                return view! { <p class="quiet">"Qui troverai gli allenamenti fatti."</p> }.into_any();
            }
            let bars = StoredValue::new(bars.get());
            // by id: a session stays open while its ratings change
            view! {
                <For
                    each=move || ctx.data.with(|d| d.as_ref().map(|d| d.sessions.clone()).unwrap_or_default())
                    key=|s| s.id.clone()
                    let:s
                >
                    <PastSession session=s bars delete/>
                </For>
            }.into_any()
        }}
    }
}

#[component]
fn PastSession(
    session: Session,
    bars: StoredValue<Vec<Bar>>,
    delete: impl Fn(String) + Copy + Send + 'static,
) -> impl IntoView {
    let ctx = ctx();
    let s = session;
    let id = StoredValue::new(s.id.clone());
    let waiting = move || ctx.outbox.with(|all| id.with_value(|id| all.iter().any(|w| w.id == *id)));
    let can_rate: Vec<String> = ratable(&s.sets).into_iter().map(String::from).collect();
    view! {
        <details class="card">
            <summary>
                <strong>{device::date(s.started_at, true)}</strong>
                <span class="quiet">
                    {format!(
                        "Seduta {} · {} min · {}{}",
                        s.workout,
                        (s.ended_at - s.started_at) / 60,
                        bars.with_value(|bars| volume_text(bars, &s)),
                        if s.light { " · leggera" } else { "" },
                    )}
                    {move || waiting().then_some(" · da inviare")}
                </span>
            </summary>
            <dl>
                {s.exercises().into_iter().map(|e| {
                    let sets = bars.with_value(|bars| sets_text(bars, &s, e));
                    let can_rate = can_rate.iter().any(|c| c == e);
                    view! { <PastExercise id exercise=e.to_string() sets minutes=s.minutes_on(e) can_rate/> }
                }).collect_view()}
            </dl>
            <button class="plain" on:click=move |_| delete(id.get_value())>"Elimina"</button>
        </details>
    }
    .into_any()
}

/// An exercise of a past session, whose rating can still be given or changed.
#[component]
fn PastExercise(
    /// Of the session.
    id: StoredValue<String>,
    exercise: String,
    sets: String,
    minutes: Option<i64>,
    can_rate: bool,
) -> impl IntoView {
    let ctx = ctx();
    let name = info(&exercise).name;
    let exercise = StoredValue::new(exercise);
    let open = RwSignal::new(false);
    let rated = Signal::derive(move || {
        ctx.data.with(|d| {
            let session = id.with_value(|id| d.as_ref()?.sessions.iter().find(|s| s.id == *id))?;
            exercise.with_value(|e| session.rating(e))
        })
    });
    view! {
        <dt>{name}</dt>
        <dd>
            {sets}
            {minutes.map(|m| view! { <span class="quiet">{format!(" · {m} min")}</span> })}
            {move || rated.get().map(|r| view! { <span class="quiet">{format!(" · {}", r.label().to_lowercase())}</span> })}
            {can_rate.then(|| view! {
                <button
                    class="small rate"
                    aria-label=format!("Giudizio {name}")
                    aria-expanded=move || open.get().to_string()
                    on:click=move |_| open.update(|o| *o = !*o)
                >
                    {move || if rated.get().is_some() { "Cambia giudizio" } else { "Com'è andato?" }}
                </button>
            })}
        </dd>
        {move || open.get().then(|| view! {
            <dd class="wide">
                <Ratings name rated rate=move |r| {
                    ctx.rate_past(&id.get_value(), &exercise.get_value(), r);
                    open.set(false);
                }/>
            </dd>
        })}
    }
    .into_any()
}

// ---------------------------------------------------------------------------
// Progress

const W: f64 = 340.0;
const H: f64 = 210.0;
const LEFT: f64 = 34.0;
const RIGHT: f64 = 14.0;
const TOP: f64 = 24.0;
const BOTTOM: f64 = 26.0;

#[component]
fn Progress() -> impl IntoView {
    let ctx = ctx();
    // the exercises done at least once, in the order of the catalog
    let done = Memo::new(move |_| {
        ctx.data.with(|d| {
            let sessions = d.as_ref().map(|d| d.sessions.as_slice()).unwrap_or_default();
            CATALOG
                .iter()
                .filter(|i| sessions.iter().any(|s| s.best(&[], i.id).is_some()))
                .map(|i| i.id)
                .collect::<Vec<_>>()
        })
    });
    let chosen = RwSignal::new(None::<&'static str>);
    let shown = move || chosen.get().filter(|c| done.with(|d| d.contains(c))).or_else(|| done.with(|d| d.first().copied()));
    view! {
        <h1>"Progressi"</h1>
        <div class="chips">
            {move || done.get().into_iter().map(|e| view! {
                <button
                    class:selected=move || shown() == Some(e)
                    aria-pressed=move || (shown() == Some(e)).to_string()
                    on:click=move |_| chosen.set(Some(e))
                >{info(e).name}</button>
            }).collect_view()}
        </div>
        {move || {
            let Some(exercise) = shown() else {
                return view! { <p class="quiet">"Ancora nessuna serie registrata."</p> }.into_any();
            };
            let info = info(exercise);
            let (sessions, bars) = ctx.data.get().map(|d| (d.sessions, d.plan.bars)).unwrap_or_default();
            // (time, value), oldest first
            let points: Vec<_> = sessions.iter().rev()
                .filter_map(|s| Some((s.started_at, s.best(&bars, exercise)?)))
                .collect();
            let (title, unit) = match info.equipment {
                Equipment::Body => ("Ripetizioni per allenamento", "ripetizioni"),
                Equipment::Dumbbells | Equipment::Dumbbell => ("Manubrio più pesante", "kg"),
                Equipment::Bar(_) => ("Peso massimo per allenamento", "kg"),
            };
            view! {
                <section class="card">
                    <h2>{title}</h2>
                    <Chart points unit/>
                </section>
                <h2>"Serie fatte"</h2>
                <dl class="card">
                    {sessions.iter().filter(|s| s.best(&bars, exercise).is_some()).map(|s| view! {
                        <dt>{device::date(s.started_at, false)}</dt>
                        <dd>{sets_text(&bars, s, exercise)}</dd>
                    }).collect_view()}
                </dl>
            }.into_any()
        }}
    }
}

/// A value over time (`points`: seconds, value); touch a point to read it.
#[component]
fn Chart(points: Vec<(i64, f64)>, unit: &'static str) -> impl IntoView {
    let (first, last) = (points[0].0, points[points.len() - 1].0);
    let min = points.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let max = points.iter().map(|p| p.1).fold(0.0, f64::max);
    // round ticks, at most five
    let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0]
        .into_iter()
        .find(|s| (max / s).ceil() - (min / s - 0.5).floor() <= 4.0)
        .unwrap_or(100.0);
    let low = (min / step - 0.5).floor().max(0.0) * step;
    // all equal: the line in the middle
    let high = ((max / step).ceil() * step).max(low + step) + if min == max { step } else { 0.0 };
    let x = move |t: i64| {
        let width = W - LEFT - RIGHT;
        if first == last { LEFT + width / 2.0 } else { LEFT + width * (t - first) as f64 / (last - first) as f64 }
    };
    let y = move |v: f64| H - BOTTOM - (H - TOP - BOTTOM) * (v - low) / (high - low);

    let xy: Vec<_> = points.iter().map(|&(t, v)| (x(t), y(v))).collect();
    let line = xy.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
    let selected = RwSignal::new(points.len() - 1);
    let ticks = (0..=((high - low) / step).round() as u32).map(|i| low + f64::from(i) * step);
    // each point is touched in the whole column around it
    let areas = (0..xy.len()).map(|i| {
        let from = if i == 0 { 0.0 } else { (xy[i - 1].0 + xy[i].0) / 2.0 };
        let to = if i + 1 == xy.len() { W } else { (xy[i].0 + xy[i + 1].0) / 2.0 };
        view! {
            <rect x=from y=0 width=to - from height=H fill="transparent"
                on:pointerenter=move |_| selected.set(i)
                on:click=move |_| selected.set(i)/>
        }
    }).collect_view();
    let marks = StoredValue::new(xy.clone());
    let values = StoredValue::new(points);
    let number = |v: f64| kg((v * f64::from(KG)).round() as u32);
    view! {
        <p class="reading">
            {move || {
                let (t, v) = values.with_value(|p| p[selected.get()]);
                view! { <strong>{format!("{} {unit}", number(v))}</strong>" "<span class="quiet">{device::date(t, false)}</span> }
            }}
        </p>
        <svg class="chart" viewBox=format!("0 0 {W} {H}") role="img"
            aria-label="Grafico dei progressi; gli stessi dati sono nell'elenco sotto">
            {ticks.map(|v| view! {
                <line class="grid" x1=LEFT x2=W - RIGHT y1=y(v) y2=y(v)/>
                <text x=LEFT - 6.0 y=y(v) + 4.0 text-anchor="end">{number(v)}</text>
            }).collect_view()}
            <text x=x(first) y=H - 6.0 text-anchor=if first == last { "middle" } else { "start" }>
                {device::date(first, false)}
            </text>
            {(first != last).then(|| view! {
                <text x=x(last) y=H - 6.0 text-anchor="end">{device::date(last, false)}</text>
            })}
            {move || {
                let x = marks.with_value(|m| m[selected.get()].0);
                view! { <line class="cross" x1=x x2=x y1=TOP - 8.0 y2=H - BOTTOM/> }
            }}
            <polyline points=line/>
            {xy.into_iter().enumerate().map(|(i, (x, y))| view! {
                <circle cx=x cy=y r=move || if selected.get() == i { 6 } else { 4 }/>
            }).collect_view()}
            {areas}
        </svg>
    }
}

// ---------------------------------------------------------------------------
// Routine

/// A change to an exercise of the routine, knowing plates and barbells.
type SlotEdit<'a> = dyn Fn(&mut crate::model::Slot, &[Plates], &[Bar]) + 'a;

#[component]
fn Routine() -> impl IntoView {
    let ctx = ctx();
    let Some(plan) = ctx.data.with(|d| d.as_ref().map(|d| d.plan.clone())) else {
        return view! { <h1>"Scheda"</h1><p class="quiet">"Carico…"</p> }.into_any();
    };
    let saved = StoredValue::new(plan.clone());
    let draft = RwSignal::new(plan.clone());
    let changed = move || {
        let now = ctx.data.with(|d| d.as_ref().map(|d| d.plan.clone()));
        now.as_ref().is_some_and(|now| draft.with(|d| d != now))
    };
    let workouts = plan.workouts.iter().enumerate().map(|(w, workout)| {
        let blocks = workout.blocks.iter().enumerate().map(|(b, block)| {
            let slots = block.iter().enumerate().map(|(i, slot)| {
                let info = slot.info();
                let at = move |d: &Plan| d.workouts[w].blocks[b][i].clone();
                let edit = move |f: &SlotEdit<'_>| {
                    draft.update(|d| {
                        let (plates, bars) = (d.plates.clone(), d.bars.clone());
                        f(&mut d.workouts[w].blocks[b][i], &plates, &bars);
                    });
                };
                let label = |what: &str| format!("Seduta {} {}, {what}", workout.name, info.name);
                let others: Vec<_> = slot.variants.iter().filter(|v| **v != slot.exercise).map(|v| crate::model::info(v).name).collect();
                view! {
                    <div class="set">
                        <p>
                            <strong>{info.name}</strong>" "
                            <span class="quiet">{move || draft.with(|d| hero_weight(&d.bars, info, at(d).load))}</span>
                        </p>
                        {(!others.is_empty()).then(|| view! {
                            <p class="quiet small">{format!("A turno con: {}", others.join(", "))}</p>
                        })}
                        <div class="grid2">
                            <Stepper
                                label=label("serie")
                                value=Signal::derive(move || format!("{} serie", draft.with(|d| at(d).sets)))
                                change=move |up| edit(&|s, _, _| s.sets = if up { s.sets + 1 } else { (s.sets - 1).max(1) })
                            />
                            <Stepper
                                label=label("ripetizioni")
                                value=Signal::derive(move || format!("{} rip.", draft.with(|d| at(d).reps)))
                                change=move |up| edit(&|s, _, _| s.reps = if up { s.reps + 1 } else { (s.reps - 1).max(1) })
                            />
                            <Stepper
                                label=label(load_label(info))
                                value=Signal::derive(move || {
                                    let load = draft.with(|d| at(d).load);
                                    match info.equipment {
                                        Equipment::Bar(_) => format!("{}/lato", kg(load)),
                                        Equipment::Dumbbells | Equipment::Dumbbell => format!("{} kg", kg(load)),
                                        Equipment::Body => format!("+{} kg", kg(load)),
                                    }
                                })
                                change=move |up| edit(&|s, plates, bars| s.load = step_load(plates, bars, &s.exercise, s.load, up))
                            />
                            <Stepper
                                label=label("pausa")
                                value=Signal::derive(move || clock(draft.with(|d| at(d).rest).into()))
                                change=move |up| edit(&|s, _, _| s.rest = if up { s.rest + 15 } else { s.rest.saturating_sub(15).max(30) })
                            />
                        </div>
                    </div>
                }
            }).collect_view();
            view! {
                <section class="card">
                    {(block.len() > 1).then(|| view! { <p class="quiet small">"In alternanza: una serie per uno"</p> })}
                    {slots}
                </section>
            }
        }).collect_view();
        view! {
            <h2>{format!("Seduta {}", workout.name)}
                <span class="quiet">{move || format!(" · circa {} min", draft.with(|d| minutes(&d.records(w))))}</span>
            </h2>
            {blocks}
        }
    }).collect_view();
    view! {
        <h1>"Scheda"</h1>
        <p class="quiet">"Le sedute si alternano. Le modifiche valgono dal prossimo allenamento."</p>
        {workouts}
        <p class="quiet">"Dischi e bilancieri sono nella pagina Attrezzi."</p>
        {move || changed().then(|| view! {
            <div class="save">
                <button on:click=move |_| draft.set(saved.get_value())>"Annulla"</button>
                <button class="primary" on:click=move |_| ctx.change_plan(draft.get_untracked())>"Salva scheda"</button>
            </div>
        })}
    }
    .into_any()
}

// ---------------------------------------------------------------------------
// Gear

/// Plates and barbells of the house, shared by everybody: what fits on each bar.
#[component]
fn GearPage() -> impl IntoView {
    let ctx = ctx();
    let Some(plan) = ctx.data.with(|d| d.as_ref().map(|d| d.plan.clone())) else {
        return view! { <h1>"Attrezzi"</h1><p class="quiet">"Carico…"</p> }.into_any();
    };
    let gear = |p: &Plan| (p.plates.clone(), p.bars.clone());
    let saved = StoredValue::new(gear(&plan));
    let draft = RwSignal::new(gear(&plan));
    let changed = move || {
        let now = ctx.data.with(|d| d.as_ref().map(|d| gear(&d.plan)));
        now.is_some_and(|now| draft.with(|d| *d != now))
    };
    let save = move |_| {
        let Some(mut plan) = ctx.data.get_untracked().map(|d| d.plan) else { return };
        (plan.plates, plan.bars) = draft.get_untracked();
        ctx.change_plan(plan);
    };
    // what each exercise on a barbell uses now
    let uses = move |i: usize| draft.with(|(_, bars)| {
        let names: Vec<_> = CATALOG
            .iter()
            .filter(|e| matches!(e.equipment, Equipment::Bar(g) if crate::model::bar_index(bars, g) == Some(i)))
            .map(|e| e.name)
            .collect();
        if names.is_empty() { "Per ora non lo usa nessun esercizio.".to_string() } else { format!("Per: {}.", names.join(", ")) }
    });
    let missing = move || draft.with(|(_, bars)| {
        crate::model::bar_index(bars, Grip::Heavy).is_none().then_some(
            "Serve almeno un bilanciere dritto: Squat, Bench, Deadlift e Rematore lo usano.",
        )
    });
    let bars = move || {
        let count = draft.with(|(_, bars)| bars.len());
        (0..count).map(|i| {
            let name = move || draft.with(|(_, b)| b.get(i).map(Bar::name).unwrap_or_default());
            let edit = move |f: &dyn Fn(&mut Bar)| draft.update(|(_, bars)| if let Some(b) = bars.get_mut(i) { f(b) });
            let fits = move || draft.with(|(plates, bars)| {
                let bar = bars.get(i)?;
                let (side, on) = most(plates, bar);
                let how = if on.is_empty() { String::new() } else {
                    format!(" ({})", on.into_iter().map(kg).collect::<Vec<_>>().join(" + "))
                };
                Some(format!("Ci stanno fino a {} kg per lato{how}: {} kg in tutto.", kg(side), kg(bar.weight + 2 * side)))
            });
            let kind_button = move |kind: BarKind| view! {
                <button
                    class:selected=move || draft.with(|(_, b)| b.get(i).is_some_and(|b| b.kind == kind))
                    aria-pressed=move || draft.with(|(_, b)| b.get(i).is_some_and(|b| b.kind == kind)).to_string()
                    on:click=move |_| edit(&|b| b.kind = kind)
                >{kind.label()}</button>
            };
            view! {
                <section class="card">
                    <h2>{name}</h2>
                    <div class="row">
                        <span>"Tipo"</span>
                        <div class="choice-row" role="group" aria-label=move || format!("{}, tipo", name())>
                            {kind_button(BarKind::Straight)}
                            {kind_button(BarKind::Curl)}
                        </div>
                    </div>
                    <div class="row">
                        <span>"Peso"</span>
                        <Stepper
                            label=format!("Bilanciere {}, peso", i + 1)
                            value=Signal::derive(move || format!("{} kg", draft.with(|(_, b)| b.get(i).map(|b| kg(b.weight)).unwrap_or_default())))
                            change=move |up| edit(&|b| b.weight = if up { b.weight + 500 } else { b.weight.saturating_sub(500).max(500) })
                        />
                    </div>
                    <div class="row">
                        <span>"Spazio per lato"</span>
                        <Stepper
                            label=format!("Bilanciere {}, spazio per lato", i + 1)
                            value=Signal::derive(move || format!("{} mm", draft.with(|(_, b)| b.get(i).map_or(0, |b| b.sleeve))))
                            change=move |up| edit(&|b| b.sleeve = if up { b.sleeve + 5 } else { b.sleeve.saturating_sub(5).max(5) })
                        />
                    </div>
                    <p class="quiet small">{fits}</p>
                    <p class="quiet small">{move || uses(i)}</p>
                    <button class="plain" on:click=move |_| draft.update(|(_, bars)| { bars.remove(i); })>
                        {move || format!("Togli il {}", name().to_lowercase())}
                    </button>
                </section>
            }
        }).collect_view()
    };
    let new_plate = RwSignal::new(String::new());
    let plates = move || {
        let sizes: Vec<u32> = draft.with(|(plates, _)| plates.iter().map(|p| p.size).collect());
        sizes.into_iter().map(|size| {
            let get = move |f: &dyn Fn(&Plates) -> u32| draft.with(|(plates, _)| plates.iter().find(|p| p.size == size).map_or(0, f));
            let edit = move |f: &dyn Fn(&mut Plates)| draft.update(|(plates, _)| {
                if let Some(p) = plates.iter_mut().find(|p| p.size == size) {
                    f(p);
                }
            });
            view! {
                <div class="set">
                    <p>
                        <strong>{format!("Da {} kg", kg(size))}</strong>" "
                        <button class="plain small" on:click=move |_| draft.update(|(plates, _)| plates.retain(|p| p.size != size))>
                            {format!("Togli i dischi da {} kg", kg(size))}
                        </button>
                    </p>
                    <div class="grid2">
                        <Stepper
                            label=format!("Dischi da {} kg", kg(size))
                            value=Signal::derive(move || format!("{} dischi", get(&|p| p.count)))
                            change=move |up| edit(&|p| p.count = if up { p.count + 1 } else { p.count.saturating_sub(1) })
                        />
                        <Stepper
                            label=format!("Spessore dei dischi da {} kg", kg(size))
                            value=Signal::derive(move || format!("{} mm", get(&|p| p.thickness())))
                            change=move |up| edit(&|p| {
                                let thick = p.thickness();
                                p.thick = if up { thick + 1 } else { thick.saturating_sub(1).max(1) };
                            })
                        />
                    </div>
                </div>
            }
        }).collect_view()
    };
    let addable = move || draft.with(|(plates, _)| {
        PLATE_SIZES.into_iter().filter(|s| !plates.iter().any(|p| p.size == *s)).collect::<Vec<_>>()
    });
    let add_plate = move |_| {
        let Ok(size) = new_plate.get_untracked().parse::<u32>() else { return };
        draft.update(|(plates, _)| {
            if !plates.iter().any(|p| p.size == size) {
                plates.push(Plates::new(size, 2));
                plates.sort_by_key(|p| std::cmp::Reverse(p.size));
            }
        });
        new_plate.set(String::new());
    };
    view! {
        <h1>"Attrezzi"</h1>
        <p class="quiet">
            "In comune per tutti. Le proposte usano solo i pesi che entrano davvero sul bilanciere, "
            "e se servono dischi nuovi ti dicono quali comprare."
        </p>
        <h2>"Bilancieri"</h2>
        <p class="quiet small">
            "Ogni esercizio prende da solo il bilanciere adatto: quelli pesanti il dritto con più spazio, "
            "Bicep il curl più leggero (o il dritto più leggero), Military il più leggero."
        </p>
        {move || missing().map(|m| view! { <p class="warning" role="alert">{m}</p> })}
        {bars}
        <div class="buttons">
            <button on:click=move |_| draft.update(|(_, bars)| bars.push(Bar::new(BarKind::Straight, 10 * KG)))>"Aggiungi dritto"</button>
            <button on:click=move |_| draft.update(|(_, bars)| bars.push(Bar::new(BarKind::Curl, 7 * KG)))>"Aggiungi curl"</button>
        </div>
        <section class="card">
            <h2>"Dischi"</h2>
            <p class="quiet small">
                "Contano a coppie, uno per lato. Spessori iniziali tipici dei dischi in ghisa: "
                "misurali e correggili, così il conto dello spazio è giusto."
            </p>
            {plates}
            <div class="row add">
                <select
                    aria-label="Tipo di disco da aggiungere"
                    prop:value=move || new_plate.get()
                    on:change=move |e| new_plate.set(event_target_value(&e))
                >
                    <option value="">"Nuovo tipo…"</option>
                    {move || addable().into_iter().map(|size| view! {
                        <option value=size.to_string()>{format!("Da {} kg", kg(size))}</option>
                    }).collect_view()}
                </select>
                <button disabled=move || new_plate.with(String::is_empty) on:click=add_plate>"Aggiungi"</button>
            </div>
        </section>
        {move || changed().then(|| view! {
            <div class="save">
                <button on:click=move |_| draft.set(saved.get_value())>"Annulla"</button>
                <button class="primary" on:click=save>"Salva attrezzi"</button>
            </div>
        })}
    }
    .into_any()
}
