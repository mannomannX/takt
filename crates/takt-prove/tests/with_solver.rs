//! `takt prove` mit Solver (plan/m6.md 2.8): bewiesen, verletzt mit im
//! Interpreter bestaetigtem Gegenbeispiel, unbewiesen mit Grund. Die Tests
//! ueberspringen sich ohne Solver (`TAKT_SOLVER`, `z3`, `cvc5`).

use takt_mir::Program;
use takt_mir::analysis::proof::{Site, parse, render};
use takt_prove::{
    CheckVerdict, ContractVerdict, Solver, Verdict, classify, classify_compositional, classify_sites, encode, find,
    prove, verify_contracts,
};

fn compile(src: &str) -> Program {
    let options = takt_sema::Options {
        policy: takt_diag::Policy::default(),
        build: takt_sema::Build::Sim,
        profile: None,
        ..Default::default()
    };
    let out = takt_sema::compile(src, &options);
    let errors: Vec<String> = out.diagnostics.iter().filter(|d| d.is_error()).map(|d| format!("{d}")).collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    out.program.expect("Programm")
}

fn corpus_with(name: &str, properties: &str) -> Program {
    let path = format!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus-try/{}"), name);
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    compile(&format!("{src}\n{properties}\n"))
}

/// Der Solver; fehlt er, scheitert der Test, es sei denn,
/// `TAKT_ALLOW_MISSING` erlaubt das Fehlen (FB-392).
fn solver() -> Option<Solver> {
    let found = Some(find()).filter(|s| !s.is_missing());
    takt_testkit::require("solver", found, "`TAKT_SOLVER` setzen oder z3/cvc5 installieren").map(cached)
}

/// Der Solver mit dem Cache seiner entschiedenen Antworten im
/// Zielverzeichnis (M11 B2 Schritt 0).
fn cached(s: Solver) -> Solver {
    s.cached(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("solver-cache"))
}

/// Ein Programm, das `n` Durchlaeufe einer Schleife in `outer` Durchlaeufen ausrollt.
fn nested_loops(outer: u32, n: u32) -> Program {
    compile(&format!(
        "system:\n    language = 1\n    tick     = 10 ms\n\n\
         output total : int @ hw(\"total\") with safe = 0\n\n\
         machine m:\n    var acc : int = 0\n    initial RUN\n\n    state RUN:\n        loop:\n\
         \x20           for i in range({outer}):\n                for j in range({n}):\n\
         \x20                   acc = (acc + 1) % 1000\n            total = acc\n"
    ))
}

/// **Die Grenze des Ausrollens.** Eine Schleife ueber der Grenze ist
/// ausser Reichweite, statt das Modell ohne Ende wachsen zu lassen:
/// `watchdog.takt` rollte 1000 × 3000 Durchlaeufe aus (FB-403). Darunter
/// kodiert er weiter; der Test braucht keinen Solver.
#[test]
fn a_loop_beyond_the_unroll_limit_is_out_of_reach() {
    let limit = u32::try_from(takt_prove::encode::UNROLL_LIMIT).expect("Grenze");
    for (outer, n) in [(64, limit / 64), (1, limit)] {
        let e = encode(&nested_loops(outer, n)).expect_err("ueber der Grenze");
        assert!(e.what.contains("Durchlaeufe"), "{}", e.what);
    }
    let r = encode(&nested_loops(1, limit - 1));
    assert!(r.is_ok(), "an der Grenze: {:?}", r.err());
}

/// **Tiefe Terme im Stack eines Tests.** Ein Pfad an der Grenze vertieft
/// den Term des Akkumulators um jeden Durchlauf; Kodieren, Auswerten,
/// Schreiben als SMT-LIB2 und Abbauen rekursieren nicht ueber die Tiefe.
/// Vorher sprengten 64 × 64 Durchlaeufe den Stack (FB-403).
#[test]
fn a_path_at_the_unroll_limit_fits_the_stack_of_a_test() {
    let limit = u32::try_from(takt_prove::encode::UNROLL_LIMIT).expect("Grenze");
    let model = encode(&nested_loops(1, limit - 1)).expect("an der Grenze");
    let states = model.simulate(3, &|_, _| None);
    let total = |k: usize| match states[k].get("s.out.total") {
        Some(takt_prove::Val::Int(t)) => *t,
        other => panic!("{other:?}"),
    };
    // Jeder Tick zaehlt die Durchlaeufe des Pfads modulo 1000.
    assert_eq!((total(3) - total(2)).rem_euclid(1000), i64::from(limit - 1) % 1000);
    let text = takt_prove::export(&model, 2);
    assert!(text.contains("(check-sat)"));
}

/// Eine Maschine mit den Deklarationen `top`, der Variablen `var` und
/// `body` im Tick.
fn machine_with(top: &str, var: &str, body: &str) -> Program {
    compile(&format!(
        "system:\n    language = 1\n    tick     = 10 ms\n\n{top}\n\
         output n : int @ hw(\"n\") with safe = 0\n\n\
         machine m:\n    var {var}\n    initial RUN\n\n    state RUN:\n        loop:\n\
         \x20           n = 1\n{body}"
    ))
}

/// **Die Grenze des Zustands.** Das Flash-Modell der Prelude haelt 256
/// Chunks zu 256 Byte, ueber 65 000 Blaetter; jede Verzweigung mischte sie
/// alle, und der Wahrheitstest der Matrix starb daran am Speicher (FB-485).
/// Seit grosse Sammlungen Arrays der SMT-Theorie sind (FB-497), haelt es je
/// Blatt eines Chunks ein Array nach dem Schluessel. Eine map, ueber die
/// `for (k, v)` laeuft, bleibt aus Slots und darum ueber der Grenze.
#[test]
fn a_state_beyond_the_limit_is_out_of_reach() {
    let r = encode(&machine_with("", "mem : map<int, bytes<256>, 256> = default", ""));
    let model = r.unwrap_or_else(|e| panic!("in Reichweite: {}", e.what));
    assert!(model.state.len() < 100, "{} Orte", model.state.len());
    let walked = "            for (k, v) in mem:\n                n = k % 7\n";
    let e =
        encode(&machine_with("", "mem : map<int, bytes<200>, 256> = default", walked)).expect_err("ueber der Grenze");
    assert!(e.what.contains(&takt_prove::encode::STATE_LIMIT.to_string()), "{}", e.what);
    let r = encode(&machine_with("", "mem : map<int, bytes<64>, 256> = default", walked));
    assert!(r.is_ok(), "unter der Grenze: {:?}", r.err());
}

/// **Die Knotengrenze vor dem Bau.** Wartet ein Element aus 4096 Byte
/// ueber Commits, weil der Treiber je Tick ein Byte abholt, rechnet jeder
/// Commit fuer jeden der 8192 Plaetze jedes Element aus den abgeholten
/// Bytes; das sind weit ueber 16 Millionen Knoten, und der Kodierer lehnt
/// ab, bevor er einen baut (FB-485). `send` selbst in einen Puffer aus
/// Arrays kostet je Byte wenige Knoten (FB-497).
#[test]
fn a_send_beyond_the_node_limit_is_refused_before_it_is_built() {
    let reader = "input  rx : stream<bytes<4096>> @ hw(\"bus/x\") with max_rate = 100 Hz, capacity = 2\n\
                  output tx : stream<bytes<4096>> @ sim(\"bus/x\") with max_rate = 100 Hz, capacity = 8192\n\
                  output seen : int @ hw(\"seen\") with safe = 0\n\n\
                  machine r:\n    initial RUN\n    state RUN:\n        on rx as e:\n            seen = e.data.len\n";
    let built = takt_prove::term::built();
    let program = machine_with(reader, "page : bytes<4096> = default", "            send tx, page\n");
    let e = encode(&program).expect_err("ueber der Grenze");
    assert!(e.what.contains(&takt_prove::encode::MODEL_LIMIT.to_string()), "{}", e.what);
    assert!(takt_prove::term::built() - built < takt_prove::encode::MODEL_LIMIT / 4, "gebaut, dann abgelehnt");
    let direct = "output rx : stream<bytes<4096>> @ hw(\"rx\") with capacity = 4096";
    let built = takt_prove::term::built();
    let program = machine_with(direct, "page : bytes<4096> = default", "            send rx, page\n");
    encode(&program).unwrap_or_else(|e| panic!("ein Puffer aus Arrays: {}", e.what));
    assert!(takt_prove::term::built() - built < 1 << 20, "{} Knoten", takt_prove::term::built() - built);
}

/// **Ein Pfad durch einen grossen Puffer** (FB-497): Das Element vom Rand
/// ist ein Array aus 300 Bytes; der Solver waehlt sein letztes Byte, der
/// Stimulus schreibt es Byte fuer Byte, und der Interpreter bestaetigt den
/// Fault.
#[test]
fn a_path_through_a_large_buffer_is_confirmed() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input  rx   : stream<bytes<300>> @ hw(\"bus/rx\") with max_rate = 100 Hz, capacity = 2
output seen : int in 0..300 @ hw(\"o/seen\") with safe = 0

machine m:
    initial RUN
    state RUN:
        on rx as e:
            seen = e.data.len
            check not (e.data.len == 300 and e.data[299] == 90), \"Marke\"
",
    );
    let model = encode(&p).expect("kodierbar");
    assert!(model.inputs.iter().any(|(n, _)| n == "i.stream.rx.0.v[*]"), "das Element ist ein Array");
    let reports = classify(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let check = reports.iter().find(|r| r.kind == "check").expect("die `check`-Stelle");
    let CheckVerdict::Reachable { stimulus, .. } = &check.verdict else { panic!("{check:?}") };
    assert!(stimulus.contains("in rx 0x") && stimulus.contains("5a t="), "{stimulus}");
}

/// **Eine induktive Invariante ueber einer grossen map** (FB-497): Die map
/// steht nach ihren Schluesseln; der Schluessel 500 kommt nie hinein. Die
/// k-Induktion sieht einen freien Zustand, in dem er steht; Spacer findet,
/// dass er nie belegt ist.
#[test]
fn an_inductive_invariant_over_a_large_map_is_proven() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

output hit : bool @ hw(\"o/hit\") with safe = false

machine m:
    var table : map<int, int, 300> = default
    var t     : int in 0..9 = 0
    var r     : bool = false
    initial RUN
    state RUN:
        loop:
            t = (t + 1) % 10
            r = table.insert(t, t)
            hit = table.get(500).valid

property never_hit: never(hit)
",
    );
    let model = encode(&p).expect("kodierbar");
    assert!(model.state.iter().any(|v| v.name == "s.m.v.table[*].has"), "die map steht nach Schluesseln");
    let reports = prove(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    assert_eq!(reports[0].verdict, Verdict::Proven { k: 0, assumptions: vec![] }, "{:?}", reports[0]);
}

#[test]
fn an_inductive_invariant_is_proven() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("01_minimal.takt", "property vent_on_safe: always(tank_guard.state == SAFE implies vent)");
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].verdict, Verdict::Proven { k: 2, assumptions: vec![] }, "{:?}", reports[0]);
}

#[test]
fn a_violation_yields_a_counterexample_the_interpreter_confirms() {
    let Some(solver) = solver() else { return };
    // Im Normalbetrieb: Ein Abort oeffnet das Ventil schneller (13.3).
    let nominal = "input outer : bool @ hw(\"sys/outer_fault\")\nassumption nominal: never(outer)";
    let p = corpus_with("01_minimal.takt", &format!("{nominal}\nproperty never_vents: never(vent)"));
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 4, &solver, 60).expect("Solver laeuft");
    let report = reports.iter().find(|r| r.name == "never_vents").expect("die Eigenschaft");
    let Verdict::Violated { at, stimulus } = &report.verdict else { panic!("{report:?}") };
    // `start`, dann ein Tankdruck ueber LIMIT: der Fault-Pfad oeffnet das Ventil.
    assert!(*at <= 4, "{at}");
    assert!(stimulus.contains("cmd start") && stimulus.contains("in tank_p "), "{stimulus}");
}

/// B3: `check tank_p < LIMIT` in 01 ist erreichbar — der Pfad ist ein
/// Stimulus, den der Interpreter bestaetigt.
#[test]
fn a_reachable_check_gets_its_path() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("01_minimal.takt", "");
    let model = encode(&p).expect("kodierbar");
    // Dazu die Lesestellen von `tank_p` (3.5): Ein ungueltiger Druck faultet.
    assert_eq!(model.checks.iter().filter(|c| c.kind == "check").count(), 1);
    let reports = classify(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    let check = reports.iter().find(|r| r.kind == "check").expect("die `check`-Stelle");
    let CheckVerdict::Reachable { at, stimulus } = &check.verdict else { panic!("{check:?}") };
    assert!(*at <= 3, "{at}");
    assert!(stimulus.contains("cmd start"), "{stimulus}");
    assert_eq!(check.machine, "tank_guard");
}

/// B3: eine Pruefung, die der Typ schon garantiert, ist bewiesen
/// unerreichbar — die Ranges des Zustands sind Invarianten der Kodierung.
/// Die Fehlerbedingung allein entscheidet das, ohne Pfad (FB-511): k = 1.
#[test]
fn a_check_the_types_guarantee_is_proven_unreachable() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 1 ms

output r : int in 0..200 @ hw(\"o/r\") with safe = 0

machine f:
    var n : int in 0..200 = 0
    initial RUN
    state RUN:
        loop:
            n = (n + 1) % 200
            r = n
            check n <= 200, \"never\"
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = classify(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    assert_eq!(reports[0].verdict, CheckVerdict::Unreachable { k: 1 }, "{:?}", reports[0]);
}

/// **Kleine Anfragen zuerst** (FB-511 Schritt 2): `RUN` erreicht erst ein
/// Lauf ueber 500 Ticks, und nur dort ruft `half` mit `g`: Das Produkt in
/// `half` ist endlich, weil `g` eine Range hat. Die Sema sieht den
/// Parameter ohne Range, die Fehlerbedingung allein entscheidet es.
/// Die Division durch `x` hinter `x != 0` nicht: Allein kann `x` null sein,
/// auf dem Pfad nie, und die Induktion mit k = 1 beweist sie. Die Division
/// in `WAIT` faultet im ersten Tick; ihren Pfad findet BMC mit Tiefe 1, und
/// kein Beweis ohne Pfad spricht sie frei. Gefragt sind nur Divisionen und
/// Endlichkeit: Das Lesen von `x` in `RUN` faultet erst nach 500 Ticks.
#[test]
fn small_queries_decide_before_deep_ones() {
    let Some(solver) = solver() else { return };
    let src = "system:
    language = 1
    tick     = 10 ms

input  x : int in -5..5 @ hw(\"i/x\")
output w : int @ hw(\"o/w\") with safe = 0
output r : float @ hw(\"o/r\") with safe = 0

fn half(v: float) -> float:
    return v * 0.5

machine f:
    var g : float in 0..10 = 1
    initial WAIT
    state WAIT:
        loop:
            w = 100 / x
        after 5 s: -> RUN
    state RUN:
        loop:
            g = g + 0.5 if g < 9.0 else 0.0
            r = half(g)
            if x != 0:
                w = 200 / x
";
    let p = compile(src);
    let whole = encode(&p).expect("kodierbar");
    let divisions = |c: &takt_prove::CheckSite| c.kind == "div" || c.kind == "fin";
    let (sites, _) = classify_sites(&p, Some(&whole), 3, &solver, 60, &divisions).expect("Solver laeuft");
    let at = |text: &str, kind: &str| {
        let start = src.find(text).expect("im Quelltext") as u32;
        let end = start + text.len() as u32;
        let site = sites.iter().find(|s| s.kind == kind && s.span.start >= start && s.span.end <= end);
        site.unwrap_or_else(|| panic!("keine Stelle `{kind}` in `{text}`: {sites:?}")).verdict.clone()
    };
    let first = at("100 / x", "div");
    assert!(matches!(first, CheckVerdict::Reachable { at, .. } if at <= 1), "{first:?}");
    assert_eq!(at("v * 0.5", "fin"), CheckVerdict::Unreachable { k: 1 });
    assert_eq!(at("200 / x", "div"), CheckVerdict::Unreachable { k: 1 });
}

/// **Ein Pfad jenseits der Tiefe** (M11 Strang B2, Schritt 3): Der Zaehler
/// laeuft im Tick 20 ueber seine Range. Bis Tiefe 3 gibt es keinen Pfad, der
/// Induktionsschritt bleibt offen, und die Invariantensuche sieht den Pfad
/// dahinter. Die Vertiefung findet ihn mit BMC der Tiefe 24 am Gesamtmodell,
/// und der Interpreter bestaetigt ihn.
#[test]
fn a_path_beyond_the_depth_is_found_by_deepening() {
    let Some(solver) = solver() else { return };
    let src = "system:
    language = 1
    tick     = 10 ms

output o : int @ hw(\"o/o\") with safe = 0

machine m:
    var c : int in 0..20 = 0
    initial RUN
    state RUN:
        loop:
            c = c + 1
            o = c
";
    let p = compile(src);
    let whole = encode(&p).expect("kodierbar");
    let (sites, _) = classify_compositional(&p, Some(&whole), 3, &solver, 60).expect("Solver laeuft");
    let start = src.find("c = c + 1").expect("im Quelltext") as u32;
    let site = sites.iter().find(|s| s.kind == "range" && s.span.start == start);
    let site = site.unwrap_or_else(|| panic!("keine Stelle `range` an `c = c + 1`: {sites:?}"));
    let CheckVerdict::Reachable { at, stimulus } = &site.verdict else { panic!("{site:?}") };
    assert_eq!(*at, 20, "{stimulus}");
}

/// B2: das `ensures` des Begrenzers haelt aus jedem typkonformen Zustand;
/// sein `requires` kann an der Aufrufstelle verletzt sein — der Pfad kommt
/// aus dem Modell, weil der Interpreter Vertraege nicht prueft.
#[test]
fn block_contracts_are_proven_and_their_call_sites_classified() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("48_contracts.takt", "");
    let model = encode(&p).expect("kodierbar");
    let contracts = verify_contracts(&model, &solver, 60).expect("Solver laeuft");
    assert_eq!(contracts.len(), 1);
    assert_eq!(contracts[0].verdict, ContractVerdict::Proven, "{:?}", contracts[0]);
    let sites = classify(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "requires").expect("requires-Stelle");
    let CheckVerdict::Reachable { at, stimulus } = &site.verdict else { panic!("{site:?}") };
    assert!(*at <= 2 && stimulus.contains("in level -"), "{at} {stimulus}");
    // Ein Vertrag, der nicht haelt: das Ergebnis ist nicht immer kleiner als `x`.
    let p = corpus_with("48_contracts.takt", "").clone();
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus-try/48_contracts.takt"))
        .expect("Korpus")
        .replace("ensures result <= hi", "ensures result < x");
    let bad = compile(&src);
    let model = encode(&bad).expect("kodierbar");
    let contracts = verify_contracts(&model, &solver, 60).expect("Solver laeuft");
    let ContractVerdict::Violated { values } = &contracts[0].verdict else { panic!("{:?}", contracts[0]) };
    assert!(values.contains("limiter.step.x = "), "{values}");
    let _ = p;
}

/// Wahr, aber nicht k-induktiv, mit Fliesskomma im Kegel: Die
/// Invariantensuche macht es frei und beweist die Eigenschaft (13.3, M11
/// Strang B2 Schritt 2); vorher blieb sie mit „Induktionsschritt offen“.
#[test]
fn a_true_but_not_inductive_property_is_proven_by_an_invariant() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("01_minimal.takt", "property never_both: never(vent and tank_guard.state == WATCH)");
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    assert!(matches!(reports[0].verdict, Verdict::Proven { k: 0, .. }), "{:?}", reports[0]);
}

/// **Ein Pfad durch eine freie Variable zaehlt nicht** (13.3): `a` und `b`
/// zaehlen unter `x > 1.0` und `1.0 < x`, also gemeinsam; frei gemacht sind
/// es zwei Variablen, und die Suche findet einen Pfad, den es nicht gibt.
/// Die Eigenschaft bleibt unbewiesen, mit dem Grund, und `takt prove`
/// folgt dem Pfad nicht.
#[test]
fn a_path_through_a_free_variable_is_not_followed() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

output y : int in 0..6 @ hw(\"o/y\") with safe = 0

machine m:
    pub var a : int in 0..6 = 0
    pub var b : int in 0..6 = 0
    var x : float = 0.0
    initial RUN
    state RUN:
        loop:
            x = x * 0.5 + 1.0
            if x > 1.0 and a < 6:
                a = a + 1
            if 1.0 < x and b < 6:
                b = b + 1
            y = a

property apart: never(m.a == 3 and m.b == 5)
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    let Verdict::Unproven { reason } = &reports[0].verdict else { panic!("{:?}", reports[0]) };
    assert!(reason.contains("Induktionsschritt offen") && reason.contains("freie Variable"), "{reason}");
}

/// **Eine offene Suche nennt, wie sie endete** (13.3): Fuer den Rest ueber
/// `div` braucht Spacer rund 100 s (FB-802); mit 2 s je Anfrage endet die
/// Invariantensuche im Zeitlimit, und der Grund sagt es. Ohne Fliesskomma im
/// Kegel laeuft der Induktionsschritt in Millisekunden durch und zeitueberschreitet
/// auf langsameren CPUs nicht schon vor Spacer.
#[test]
fn an_open_invariant_search_names_its_time_limit() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

output y : int in 0..6 @ hw(\"o/y\") with safe = 0

machine m:
    var a : int in 0..6 = 0
    var b : int in 0..6 = 0
    initial RUN
    state RUN:
        loop:
            a = (a + 1) % 7
            b = (b + 1) % 7
            check a != 3 or b != 5, \"nie\"
            y = a
",
    );
    let model = encode(&p).expect("kodierbar");
    let sites = classify(&model, &p, 1, &solver, 2).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "check").expect("die Pruefstelle");
    let CheckVerdict::Undecided { reason } = &site.verdict else { panic!("{}", site.text()) };
    assert!(reason.contains("Induktionsschritt offen") && reason.contains("Spacer im Zeitlimit (2 s)"), "{reason}");
}

/// P3 (11.3): Eine implizite Range-Pruefung, die ein Uebergang unerreichbar
/// macht, ist bewiesen; die Beweisdatei laesst sie im Codegen aus.
#[test]
fn an_unreachable_implicit_check_is_proven_and_its_proof_drops_it() {
    let Some(solver) = solver() else { return };
    let src = "system:
    language = 1
    tick     = 10 ms

output y : int @ hw(\"o/y\") with safe = 0

machine counter:
    fault -> SAFE
    var x : int in 0..100 = 0
    initial RUN
    state RUN:
        loop:
            x = x + 1
            y = x
        when x >= 50:
            -> RESET
    state RESET:
        loop:
            x = 0
            -> RUN
    state SAFE:
        enter:
            y = 7
";
    let p = compile(src);
    let model = encode(&p).expect("kodierbar");
    let sites = classify(&model, &p, 5, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "range").expect("Range-Stelle");
    let CheckVerdict::Unreachable { k } = site.verdict else { panic!("{site:?}") };

    let hash = takt_mir::review::hash_of(src.as_bytes());
    let text =
        render(&hash, "z3 4.13.4", &[Site { start: site.start, end: site.span.end, kind: site.kind.clone(), k }]);
    let proof = parse(&text).expect("Beweisdatei");
    let options = takt_sema::Options {
        policy: takt_diag::Policy::default(),
        build: takt_sema::Build::Sim,
        profile: None,
        ..Default::default()
    };
    let out = takt_sema::compile_with(src, &options, Some(&proof));
    assert!(!out.has_errors(), "{:?}", out.diagnostics);
    assert_eq!(out.report.checks.get("Declared").copied().unwrap_or(0), 0, "{:?}", out.report.checks);
}

/// **FB-618.** Die Beweisdatei laesst die Gueltigkeitspruefung vor
/// `xs.min()` aus, wie in `sim/14_7`; der Zugriff steht dann direkt am
/// Input, und das Modell nahm ihn fuer einen Zugriff auf die Qualitaet, den
/// es nicht kennt. Eine Reduktion liest den Input wie ohne Beweis.
#[test]
fn a_reduction_over_an_input_stays_encodable_under_a_proof() {
    let src = "system:
    language = 1
    tick     = 10 ms

input  xs : [4] int in 0..9 @ hw(\"i/xs[0:4]\")
output y  : int @ hw(\"o/y\") with safe = 0

machine m:
    initial RUN
    state RUN:
        loop:
            y = xs.min()
";
    let valid: Vec<Site> = takt_interp::coverage::sites(&compile(src))
        .iter()
        .filter(|s| takt_mir::analysis::walk::name_of_tag(s.tag) == "valid")
        .map(|s| Site { start: s.start, end: s.end, kind: "valid".into(), k: 1 })
        .collect();
    assert!(!valid.is_empty(), "eine Gueltigkeitspruefung am Input");
    let hash = takt_mir::review::hash_of(src.as_bytes());
    let proof = parse(&render(&hash, "z3 4.13.4", &valid)).expect("Beweisdatei");
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile_with(src, &options, Some(&proof));
    assert!(!out.has_errors(), "{:?}", out.diagnostics);
    if let Err(e) = encode(&out.program.expect("Programm")) {
        panic!("{}", e.what);
    }
}

/// P3: Eine implizite Range-Pruefung mit Pfad — der Interpreter bestaetigt
/// den Fault.
#[test]
fn a_reachable_implicit_check_gets_its_path() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("19_faults.takt", "");
    let model = encode(&p).expect("kodierbar");
    let sites = classify(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "range").expect("Range-Stelle");
    let CheckVerdict::Reachable { at, .. } = &site.verdict else { panic!("{site:?}") };
    assert_eq!((*at, site.machine.as_str()), (1, "f"));
}

/// 13.3: Je Maschine, mit Ψ als freier Eingabe in seiner Range. Der
/// Erzeuger formatiert eine Fliesskommazahl und ist nicht kodierbar — das
/// Modell rechnet keine Dezimalzahl um —; der Verbraucher wird trotzdem
/// bewiesen.
#[test]
fn a_machine_is_proven_alone_when_the_whole_is_not_encodable() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

output y  : int @ hw(\"o/y\") with safe = 0
output tx : stream<u8> @ hw(\"o/tx\") with max_rate = 100000 Hz, capacity = 64

machine producer:
    pub var level : int in 0..100 = 0
    var f : float = 0.5
    initial RUN
    state RUN:
        loop:
            send tx, \"{f}\"
            level = (level + 1) % 101

machine consumer:
    var x : int in 0..100 = 0
    initial RUN
    state RUN:
        loop:
            x = x + (producer.level % 2)
            y = x
        when x >= 50:
            -> RESET
    state RESET:
        loop:
            x = 0
            -> RUN
",
    );
    assert!(encode(&p).is_err(), "das Ganze ist nicht kodierbar");
    let (sites, notes) = classify_compositional(&p, None, 5, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "range").unwrap_or_else(|| panic!("Range-Stelle: {notes:?}"));
    assert!(site.machine == "consumer" && matches!(site.verdict, CheckVerdict::Unreachable { .. }), "{site:?}");
}

/// **z3 und cvc5 widersprechen sich nicht** (M11 Schritt 28c, 2.13 h): Am
/// Programm `name` beweist keiner eine Pruefstelle unerreichbar, die der
/// andere mit bestaetigtem Pfad erreicht, und keiner eine Eigenschaft, die
/// der andere widerlegt. Unentschieden darf jeder bleiben — cvc5 sucht keine
/// Invariante nach Horn-Klauseln. Ergebnis: wie viele Stellen beide
/// entschieden; `None` ohne beide Solver. Je Programm ein Test, damit
/// nextest sie zugleich faehrt (B2 Schritt 0).
fn solvers_agree_on(name: &str) -> Option<usize> {
    let need = |name: &str| {
        let found = Some(takt_prove::named(name)).filter(|s| !s.is_missing());
        takt_testkit::require(name, found, "nach `~/.takt/bin` legen (z3 4.13.4, cvc5 1.2.0)").map(cached)
    };
    let (Some(z3), Some(cvc5)) = (need("z3"), need("cvc5")) else { return None };
    let mut decided = 0;
    let p = corpus_with(name, "");
    let whole = encode(&p).ok();
    let judge = |solver: &Solver| {
        let checks = classify_compositional(&p, whole.as_ref(), 3, solver, 30).expect("Solver laeuft").0;
        let props = whole.as_ref().map(|m| prove(m, &p, 3, solver, 30).expect("Solver laeuft")).unwrap_or_default();
        (checks, props)
    };
    let ((zc, zp), (cc, cp)) = (judge(&z3), judge(&cvc5));
    for z in &zc {
        let Some(c) = cc.iter().find(|c| c.start == z.start && c.kind == z.kind && c.machine == z.machine) else {
            panic!("{name}: cvc5 kennt `{} {}` nicht", z.kind, z.start)
        };
        let contradiction = matches!(
            (&z.verdict, &c.verdict),
            (CheckVerdict::Unreachable { .. }, CheckVerdict::Reachable { .. })
                | (CheckVerdict::Reachable { .. }, CheckVerdict::Unreachable { .. })
        );
        assert!(!contradiction, "{name} {} {}: z3 {:?}, cvc5 {:?}", z.kind, z.start, z.verdict, c.verdict);
        decided += usize::from(
            !matches!(z.verdict, CheckVerdict::Undecided { .. })
                && !matches!(c.verdict, CheckVerdict::Undecided { .. }),
        );
    }
    for z in &zp {
        let c = cp.iter().find(|c| c.name == z.name).expect("dieselbe Eigenschaft");
        let contradiction = matches!(
            (&z.verdict, &c.verdict),
            (Verdict::Proven { .. }, Verdict::Violated { .. }) | (Verdict::Violated { .. }, Verdict::Proven { .. })
        );
        assert!(!contradiction, "{name} `{}`: z3 {:?}, cvc5 {:?}", z.name, z.verdict, c.verdict);
    }
    Some(decided)
}

/// Beide entscheiden auch etwas: In `01_minimal` urteilen sie ueber
/// dieselben Stellen.
#[test]
fn z3_and_cvc5_do_not_contradict_each_other_on_01() {
    if let Some(decided) = solvers_agree_on("01_minimal.takt") {
        assert!(decided > 0, "keine Pruefstelle haben beide entschieden");
    }
}

#[test]
fn z3_and_cvc5_do_not_contradict_each_other_on_03() {
    solvers_agree_on("03_sequences_and_faults.takt");
}

#[test]
fn z3_and_cvc5_do_not_contradict_each_other_on_19() {
    solvers_agree_on("19_faults.takt");
}

#[test]
fn z3_and_cvc5_do_not_contradict_each_other_on_47() {
    solvers_agree_on("47_monitors.takt");
}

/// **Eine Vorlage wird nicht fuer sich klassifiziert** (FB-491): Ihre
/// Zustaende hat sie erst in den Instanzen. `takt prove` brach an
/// `04_blocks_and_multirate` mit einem Index ausserhalb ab.
#[test]
fn a_template_is_classified_through_its_instances() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input  sp : int in 0..100 @ hw(\"i/sp\")
output o  : int in 0..10  @ hw(\"o/o\") with safe = 0

machine scale(setpoint: input int in 0..100, out: output int in 0..10):
    initial RUN
    state RUN:
        loop:
            out = setpoint / 5

instance one = scale(setpoint = sp, out = o)
",
    );
    let whole = encode(&p).expect("kodierbar");
    let (sites, _) = classify_compositional(&p, Some(&whole), 2, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "range").unwrap_or_else(|| panic!("Range-Stelle: {sites:?}"));
    assert_eq!(site.machine, "one", "{site:?}");
    assert!(matches!(site.verdict, CheckVerdict::Reachable { .. }), "100 / 5 = 20 liegt ausserhalb 0..10: {site:?}");
}

/// Ein Pfad im Maschinenmodell wird am Gesamtmodell gesucht und dort
/// vom Interpreter bestaetigt.
#[test]
fn a_path_found_alone_is_confirmed_on_the_whole() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("19_faults.takt", "");
    let whole = encode(&p).expect("kodierbar");
    let (sites, _) = classify_compositional(&p, Some(&whole), 3, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "range").expect("Range-Stelle");
    let CheckVerdict::Reachable { at, .. } = &site.verdict else { panic!("{site:?}") };
    assert_eq!(*at, 1);
}

/// **`classify_sites` fragt nur die Stellen, die es behaelt** (FB-511):
/// ueber ihnen dieselben Urteile wie `classify_compositional`, keine anderen.
#[test]
fn classifying_some_sites_judges_them_like_all() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("19_faults.takt", "");
    let whole = encode(&p).expect("kodierbar");
    let (all, _) = classify_compositional(&p, Some(&whole), 3, &solver, 60).expect("Solver laeuft");
    let (some, _) = classify_sites(&p, Some(&whole), 3, &solver, 60, &|c| c.kind == "range").expect("Solver laeuft");
    let ranges: Vec<_> = all.into_iter().filter(|c| c.kind == "range").collect();
    assert!(!ranges.is_empty(), "19_faults hat Range-Stellen");
    assert_eq!(some, ranges);
}

/// 13.3: `max_slew` gilt als Annahme — die Aenderung ist durch die Rate seit
/// der letzten guten Lieferung beschraenkt, wie der Rand sie erzwingt (12.6),
/// genau bis auf die Rundung des Randes. Ein Tick ohne Lieferung haelt die
/// vorige Abtastung (3.5); danach springt `x` um die Rate beider Ticks, und
/// der Interpreter bestaetigt den Pfad. Drei Tests, damit nextest sie
/// zugleich faehrt (B2 Schritt 0): Das Programm mit dem Attribut `attr` und
/// der Schranke `bound`, und das Urteil ueber seine `check`-Stelle.
fn slewed(attr: &str, bound: &str) -> Option<(takt_prove::Model, CheckVerdict)> {
    let solver = solver()?;
    let p = compile(&format!(
        "system:
    language = 1
    tick     = 1 ms

input  x : float in -1000.0..1000.0 @ hw(\"i/x\"){attr}
output y : float @ hw(\"o/y\") with safe = 0.0

machine m:
    var last  : float = 0.0
    var armed : bool = false
    initial RUN
    state RUN:
        loop:
            if armed:
                check abs(x - last) <= {bound}, \"Sprung\"
            last = x
            armed = true
            y = last
"
    ));
    let model = encode(&p).expect("kodierbar");
    let sites = classify(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let site = sites.into_iter().find(|s| s.kind == "check").expect("Stelle");
    Some((model, site.verdict))
}

#[test]
fn max_slew_bounds_the_change_since_the_last_good_delivery() {
    let Some((model, verdict)) = slewed(" with max_slew = 10.0", "0.02") else { return };
    assert!(model.state.iter().any(|v| v.name == "s.q.x.good.prev"), "der letzte gute Wert liegt im Zustand");
    let CheckVerdict::Undecided { reason } = &verdict else { panic!("{verdict:?}") };
    assert!(reason.contains("kein Pfad bis Tiefe 2"), "{reason}");
}

#[test]
fn max_slew_allows_the_rate_of_both_ticks_after_a_tick_without_delivery() {
    let Some((_, verdict)) = slewed(" with max_slew = 10.0", "0.015") else { return };
    let CheckVerdict::Reachable { stimulus, .. } = &verdict else { panic!("{verdict:?}") };
    assert!(stimulus.lines().filter(|l| l.contains(" in x ")).count() < 3, "ein Tick ohne Lieferung:\n{stimulus}");
}

#[test]
fn without_max_slew_the_input_jumps() {
    let Some((_, verdict)) = slewed("", "0.02") else { return };
    assert!(matches!(verdict, CheckVerdict::Reachable { .. }), "ohne Rate springt x: {verdict:?}");
}

/// Ein Eingang bis 100, eine Variable bis 60, die ihn uebernimmt; die
/// Annahme beschraenkt ihn auf unter 50.
fn assumed(with_assumption: bool) -> Program {
    let assumption = if with_assumption { "assumption small: always(x < 50)\n" } else { "" };
    compile(&format!(
        "system:
    language = 1
    tick     = 10 ms

input x : int in 0..100 @ hw(\"i/x\")
output y : int @ hw(\"o/y\") with safe = 0

machine m:
    var v : int in 0..60 = 0
    initial RUN
    state RUN:
        loop:
            v = x
            y = v

{assumption}property below: always(x < 50)
"
    ))
}

/// INT-021: 13.3 — eine Annahme beschraenkt die Beweisverpflichtung einer
/// Eigenschaft, nicht die Typsicherheit (3.4 lehnt `assume` ab). Unter
/// `always(x < 50)` waere die Range-Pruefung von `v` unerreichbar; ohne
/// sie ist sie es nicht, und nur das darf in eine Beweisdatei.
#[test]
fn an_assumption_does_not_prove_a_check_away() {
    let Some(solver) = solver() else { return };
    let p = assumed(true);
    let model = encode(&p).expect("kodierbar");
    let sites = classify(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "range").expect("Range-Stelle");
    assert!(!matches!(site.verdict, CheckVerdict::Unreachable { .. }), "unter der Annahme bewiesen: {site:?}");
    let (sites, _) = classify_compositional(&p, Some(&model), 3, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "range").expect("Range-Stelle");
    assert!(!matches!(site.verdict, CheckVerdict::Unreachable { .. }), "unter der Annahme bewiesen: {site:?}");
}

/// INT-021: Dieselbe Eigenschaft ist mit der Annahme bewiesen, ohne sie
/// verletzt; das Urteil nennt die Annahme (13.3, „kein Urteil ohne seine
/// Annahmen"). Die Annahme selbst steht ohne sich: Frueher setzte ihre
/// Anfrage sie voraus, und sie hiess „bewiesen". Das Modell garantiert sie
/// nicht, also bleibt sie Annahme.
#[test]
fn an_assumption_proves_what_it_assumes_and_nothing_without_it() {
    let Some(solver) = solver() else { return };
    let p = assumed(true);
    let reports = prove(&encode(&p).expect("kodierbar"), &p, 3, &solver, 60).expect("Solver laeuft");
    let below = reports.iter().find(|r| r.name == "below").expect("below");
    assert_eq!(below.verdict, Verdict::Proven { k: 3, assumptions: vec!["small".into()] }, "{below:?}");
    assert!(below.text().ends_with("unter der Annahme `small`"), "{}", below.text());
    let small = reports.iter().find(|r| r.name == "small").expect("die Annahme steht im Bericht");
    assert!(small.assumption, "{small:?}");
    assert!(matches!(small.verdict, Verdict::Violated { .. }), "sie bewies sich selbst: {small:?}");
    assert!(small.text().contains("bleibt Annahme"), "{}", small.text());
    let p = assumed(false);
    let reports = prove(&encode(&p).expect("kodierbar"), &p, 3, &solver, 60).expect("Solver laeuft");
    let below = reports.iter().find(|r| r.name == "below").expect("below");
    assert!(matches!(below.verdict, Verdict::Violated { .. }), "{below:?}");
}

/// INT-020: Ein Pfad zu einer impliziten Pruefung gilt erst als
/// bestaetigt, wenn der Interpreter an *dieser* Stelle faultet — nicht an
/// irgendeiner Stelle derselben Art in derselben Maschine.
///
/// Eine abweichende Kodierung steht hier als Modell eines anderen
/// Programms mit denselben Stellen: Darin faultet `a` im zweiten Tick, im
/// Lauf nie. `c` faultet in beiden nach sechs Ticks; dieser Fault darf den
/// Pfad von `a` nicht bestaetigen.
#[test]
fn a_path_is_confirmed_only_by_its_own_site() {
    let Some(solver) = solver() else { return };
    let src = |cond: &str| {
        format!(
            "system:
    language = 1
    tick     = 10 ms

output y : int @ hw(\"o/y\") with safe = 0

machine m:
    var a : int in 0..14 = 0
    var c : int in 0..5 = 0
    initial RUN
    state RUN:
        loop:
            a = c + 14 if {cond} else 0
            c = c + 1
            y = a + c
"
        )
    };
    let (modelled, run) = (src("c < 9"), src("c > 9"));
    let model = encode(&compile(&modelled)).expect("kodierbar");
    let sites = classify(&model, &compile(&run), 8, &solver, 60).expect("Solver laeuft");
    let line = run.find("a = c + 14").expect("Zeile von a");
    let next = line + run[line..].find('\n').expect("Zeilenende");
    let a = sites
        .iter()
        .find(|s| s.kind == "range" && (line..next).contains(&(s.start as usize)))
        .unwrap_or_else(|| panic!("keine Range-Stelle an `a`: {sites:?}"));
    assert!(
        matches!(&a.verdict, CheckVerdict::Undecided { reason } if reason.contains("bestaetigt ihn nicht")),
        "der Fault von `c` bestaetigte `a`: {a:?}"
    );
}

/// Ein Urteil nennt nur die Annahmen, von denen es abhaengen kann: die im
/// Kegel seines Ziels. `calm` beschraenkt einen Input, den `below` nicht
/// liest.
#[test]
fn a_proof_names_only_the_assumptions_it_rests_on() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input x : int in 0..100 @ hw(\"i/x\")
input z : int in 0..100 @ hw(\"i/z\")
output y : int @ hw(\"o/y\") with safe = 0
output w : int @ hw(\"o/w\") with safe = 0

machine m:
    initial RUN
    state RUN:
        loop:
            y = x.or(0)
            w = z.or(0)

assumption small: always(x < 50)
assumption calm: always(z < 5)
property below: always(y < 50)
property quiet: always(w <= 100)
",
    );
    let reports = prove(&encode(&p).expect("kodierbar"), &p, 2, &solver, 60).expect("Solver laeuft");
    let verdict = |name: &str| reports.iter().find(|r| r.name == name).expect("Bericht").verdict.clone();
    assert_eq!(verdict("below"), Verdict::Proven { k: 2, assumptions: vec!["small".into()] });
    assert_eq!(verdict("quiet"), Verdict::Proven { k: 2, assumptions: vec!["calm".into()] });
}

/// Ein Solver, der auf jede Frage `word` antwortet: `unknown` oder
/// `timeout`, wie z3 und cvc5 es tun, wenn sie aufgeben.
fn answering(word: &str) -> Solver {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("takt-prove-{word}"));
    std::fs::create_dir_all(&dir).expect("Verzeichnis");
    let path = if cfg!(windows) {
        let p = dir.join("solver.cmd");
        std::fs::write(&p, format!("@echo off\r\necho {word}\r\n")).expect("Skript");
        p
    } else {
        let p = dir.join("solver.sh");
        std::fs::write(&p, format!("#!/bin/sh\necho {word}\n")).expect("Skript");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("ausfuehrbar");
        }
        p
    };
    Solver::at(path)
}

/// Ein Solver, der jedes `(check-sat)` mit `word` beantwortet und jede
/// Anfrage (nicht `--version`) in `asked.txt` neben sich zaehlt; sein
/// Verzeichnis beginnt leer. Die Anfrage ist das letzte Argument, hinter
/// den Optionen.
fn counting(word: &str) -> (Solver, std::path::PathBuf) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("takt-prove-counting-{word}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("Verzeichnis");
    let count = dir.join("asked.txt");
    let path = if cfg!(windows) {
        let p = dir.join("solver.cmd");
        let (count, hits) = (count.display(), dir.join("hits.txt").display().to_string());
        let script = format!(
            "@echo off\r\nif not \"%1\"==\"-smt2\" (\r\necho {word}\r\nexit /b 0\r\n)\r\necho x>>\"{count}\"\r\n\
             for %%a in (%*) do set \"last=%%~a\"\r\n\
             findstr /b /c:\"(check-sat)\" \"%last%\" > \"{hits}\"\r\n\
             for /f \"usebackq delims=\" %%l in (\"{hits}\") do echo {word}\r\n"
        );
        std::fs::write(&p, script).expect("Skript");
        p
    } else {
        let p = dir.join("solver.sh");
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = \"-smt2\" ] || {{ echo {word}; exit 0; }}\necho x >> '{}'\n\
             for last; do :; done\n\
             grep -x '(check-sat)' \"$last\" | while read -r l; do echo {word}; done\n",
            count.display()
        );
        std::fs::write(&p, script).expect("Skript");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("ausfuehrbar");
        }
        p
    };
    (Solver::at(path).cached(dir.join("cache")), count)
}

/// **Eine entschiedene Antwort fragt der Solver einmal** (M11 B2 Schritt 0):
/// Derselbe Lauf noch einmal nimmt sie aus dem Cache; ein Zeitlimit kommt
/// nie hinein und wird neu gefragt.
#[test]
fn a_decided_answer_is_asked_once() {
    let p = corpus_with("01_minimal.takt", "");
    let model = encode(&p).expect("kodierbar");
    let asked = |count: &std::path::Path| std::fs::read_to_string(count).map_or(0, |t| t.lines().count());
    let (solver, count) = counting("unsat");
    let first = classify(&model, &p, 2, &solver, 5).expect("das Skript laeuft");
    let n = asked(&count);
    assert!(n > 0, "der erste Lauf fragt");
    let second = classify(&model, &p, 2, &solver, 5).expect("das Skript laeuft");
    assert_eq!(asked(&count), n, "der zweite Lauf fragt nicht");
    assert_eq!(first, second, "dieselben Urteile");
    let (solver, count) = counting("timeout");
    classify(&model, &p, 2, &solver, 5).expect("das Skript laeuft");
    let n = asked(&count);
    classify(&model, &p, 2, &solver, 5).expect("das Skript laeuft");
    assert_eq!(asked(&count), 2 * n, "ein Zeitlimit fragt jedes Mal");
}

/// **Ueber der Speichergrenze bleibt die Stelle offen** (FB-607): z3 meldet
/// `(error "out of memory")`, das Urteil ist unentschieden mit diesem
/// Grund, kein Fehler und kein Haengen. Ohne Cache, damit keine fruehere
/// Antwort einspringt; cvc5 kennt keine Speichergrenze.
#[test]
fn a_solver_out_of_memory_leaves_the_sites_open() {
    let found = Some(takt_prove::named("z3")).filter(|s| !s.is_missing());
    let Some(z3) = takt_testkit::require("z3", found, "nach `~/.takt/bin` legen (z3 4.13.4)") else { return };
    let p = corpus_with("19_faults.takt", "");
    let model = encode(&p).expect("kodierbar");
    // Ein Cache behaelt die Antwort nicht: Sie haengt an der Grenze.
    let cache = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("takt-prove-out-of-memory");
    let _ = std::fs::remove_dir_all(&cache);
    let sites = classify(&model, &p, 3, &z3.with_memory(1).cached(&cache), 60).expect("das Urteil kommt");
    assert!(!sites.is_empty(), "19_faults hat Pruefstellen");
    let open = |s: &takt_prove::CheckReport| matches!(&s.verdict, CheckVerdict::Undecided { reason } if reason.contains("out of memory"));
    assert!(sites.iter().all(open), "{sites:?}");
    assert_eq!(std::fs::read_dir(&cache).map_or(0, |d| d.count()), 0, "keine Antwort im Cache");
}

/// INT-020: Was der Solver nicht entscheidet, bleibt offen — eine
/// Pruefstelle unentschieden, eine Eigenschaft unbewiesen, und der Grund
/// nennt sein Wort.
#[test]
fn an_undecided_answer_leaves_sites_and_properties_open() {
    let p = corpus_with("01_minimal.takt", "property never_vents: never(vent)");
    let model = encode(&p).expect("kodierbar");
    for word in ["unknown", "timeout"] {
        let solver = answering(word);
        assert!(solver.works(), "das Skript antwortet auf `--version`");
        let sites = classify(&model, &p, 2, &solver, 5).expect("das Skript laeuft");
        assert!(
            matches!(&sites[0].verdict, CheckVerdict::Undecided { reason } if reason.contains(word)),
            "{word}: {:?}",
            sites[0]
        );
        let reports = prove(&model, &p, 2, &solver, 5).expect("das Skript laeuft");
        assert!(
            matches!(&reports[0].verdict, Verdict::Unproven { reason } if reason.contains(word)),
            "{word}: {:?}",
            reports[0]
        );
    }
}

/// Zwei Indexpruefungen am selben Anfang: `g[i][j]` prueft `j` am
/// aeusseren und `i` am inneren Zugriff, und beide beginnen bei `g`.
const SHARED_START: &str = "system:
    language = 1
    tick     = 10 ms

input i : int in 0..5 @ hw(\"i/i\")
input j : int in 0..3 @ hw(\"i/j\")
output y : int @ hw(\"o/y\") with safe = 0

machine m:
    var g : [3] [3] int = default
    initial RUN
    state RUN:
        loop:
            y = g[i][j]
";

/// Wie viele Indexpruefungen die MIR noch traegt.
fn index_nodes(p: &Program) -> usize {
    let mut n = 0;
    for m in &p.machines {
        takt_mir::visit::for_each_expr_machine(m, &mut |e| {
            n += usize::from(matches!(
                e.kind,
                takt_mir::expr::ExprKind::Checked { kind: takt_mir::expr::CheckedKind::Index { .. }, .. }
            ));
        });
    }
    n
}

/// **FB-393, SYN-025.** Der Schluessel einer Stelle ist Anfang, Ende und
/// Art. `g[i][j]` traegt zwei Indexpruefungen mit demselben Anfang, die
/// innere ueber `g[i]` und die aeussere ueber das Ganze: zwei Stellen im
/// Bericht (`takt check --checks`), und eine Beweisdatei, die nur die
/// aeussere nennt, laesst nur sie aus. Mit dem Anfang allein liess ein
/// Beweis fuer die eine beide fallen.
#[test]
fn a_site_is_its_start_its_end_and_its_kind() {
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let before = takt_sema::compile(SHARED_START, &options);
    let p = before.program.as_ref().expect("Programm");
    assert_eq!(index_nodes(p), 2, "zwei Indexpruefungen in der MIR");
    assert_eq!(
        before.report.checks.get("Index").copied(),
        Some(2),
        "zwei Stellen im Bericht: {:?}",
        before.report.checks
    );
    let start = SHARED_START.find("g[i][j]").expect("Stelle") as u32;
    let end = start + "g[i][j]".len() as u32;
    let hash = takt_mir::review::hash_of(SHARED_START.as_bytes());
    let proof =
        parse(&render(&hash, "z3 4.13.4", &[Site { start, end, kind: "index".into(), k: 1 }])).expect("Beweisdatei");
    let after = takt_sema::compile_with(SHARED_START, &options, Some(&proof));
    assert!(!after.has_errors(), "{:?}", after.diagnostics);
    assert_eq!(
        index_nodes(after.program.as_ref().expect("Programm")),
        1,
        "nur die aeussere Pruefung ueber {start}..{end} faellt weg"
    );
}

/// Ein Strom im Modell (M11 Schritt 27c): Das Gegenbeispiel liefert ein
/// Element, auf das der Handler passt, und der Interpreter bestaetigt es;
/// was der Eintritt zusichert, ist bewiesen.
#[test]
fn a_stream_element_is_part_of_the_counterexample() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

record Frame:
    id : int in 0..9

input rx : stream<Frame> @ hw(\"bus/rx\") with max_rate = 200 Hz, capacity = 4

output alarm : bool @ hw(\"o/alarm\") with safe = false

machine watch:
    initial QUIET

    state QUIET:
        enter:
            alarm = false
        on rx matches Frame(id = 7) as e:
            -> LOUD

    state LOUD:
        enter:
            alarm = true
        after 20 ms: -> QUIET

property never_loud: never(alarm)
property quiet_is_silent: always(watch.state == QUIET implies not alarm)
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    let loud = reports.iter().find(|r| r.name == "never_loud").expect("never_loud");
    let Verdict::Violated { stimulus, .. } = &loud.verdict else { panic!("{loud:?}") };
    assert!(stimulus.contains("in rx Frame(7) t="), "{stimulus}");
    let quiet = reports.iter().find(|r| r.name == "quiet_is_silent").expect("quiet_is_silent");
    assert!(matches!(quiet.verdict, Verdict::Proven { .. }), "{quiet:?}");
}

/// Text im Gegenbeispiel (M11 Schritt 27c-2): Eine Zeile, auf die das
/// Muster mit seinem Guard passt, und eine, die der Rand kuerzt; beide
/// bestaetigt der Interpreter.
#[test]
fn a_text_line_is_part_of_the_counterexample() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input rx : stream<line<8>> @ hw(\"u/rx\") with max_rate = 100 Hz, capacity = 1

output level : int in 0..2000 @ hw(\"o/level\") with safe = 0

machine m:
    initial RUN

    state RUN:
        on rx matches \"set {n:int}\" as e when e.n >= 0 and e.n < 1000:
            level = e.n
        on rx as e when e.text.truncated:
            level = 2000

property never_high: never(level > 500 and level < 1000)
property never_cut: never(level == 2000)
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 1, &solver, 120).expect("Solver laeuft");
    let high = reports.iter().find(|r| r.name == "never_high").expect("never_high");
    let Verdict::Violated { stimulus, .. } = &high.verdict else { panic!("{high:?}") };
    assert!(stimulus.contains("in rx \"set "), "{stimulus}");
    let cut = reports.iter().find(|r| r.name == "never_cut").expect("never_cut");
    assert!(matches!(cut.verdict, Verdict::Violated { .. }), "{cut:?}");
}

/// Funktionen aus `libtaktm` (4.2) sieht der Solver uninterpretiert, mit den
/// Schranken ihres Wertebereichs: Was die Schranke traegt, ist bewiesen; ein
/// Pfad, der einen anderen Wert braucht, als die Funktion annimmt, bleibt
/// offen und sagt warum.
#[test]
fn a_bounded_function_proves_its_range_and_keeps_its_paths_open() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input  x : float in -10.0..10.0 @ hw(\"i/x\")
output y : float @ hw(\"o/y\") with safe = 0.0

machine m:
    initial RUN

    state RUN:
        loop:
            y = sin(x)

property bounded: always(y <= 1.0 and y >= -1.0)
property small: always(x != 0.0 or y < 0.5)
",
    );
    let model = encode(&p).expect("kodierbar");
    assert_eq!(model.uninterpreted, vec!["sin".to_string()]);
    let reports = prove(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let bounded = reports.iter().find(|r| r.name == "bounded").expect("bounded");
    assert!(matches!(bounded.verdict, Verdict::Proven { .. }), "{bounded:?}");
    let small = reports.iter().find(|r| r.name == "small").expect("small");
    let Verdict::Unproven { reason } = &small.verdict else { panic!("{small:?}") };
    assert!(reason.contains("`sin` uninterpretiert"), "{reason}");
}

/// Ein Capture vom Rand (8.9) steht im Gegenbeispiel in seiner Textform
/// `t;pre;post;rate;[…]`, und der Interpreter bestaetigt es.
#[test]
fn a_capture_counterexample_is_confirmed() {
    let Some(solver) = solver() else { return };
    let p = corpus_with("66_capture.takt", "property never_five: never(count == 5)");
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    let Verdict::Violated { stimulus, .. } = &reports[0].verdict else { panic!("{:?}", reports[0]) };
    assert!(stimulus.contains("in wave ") && stimulus.contains(";["), "{stimulus}");
}

/// Ein oversampelter Input (8.9) steht im Gegenbeispiel als Tick-Array; ein
/// Abtastwert ausserhalb der Range macht es `Suspect`, und der Interpreter
/// bestaetigt beides.
#[test]
fn a_samples_counterexample_is_confirmed() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input  s : samples<float in -50.0..50.0, 4> @ hw(\"adc/s\") with rate = 400 Hz, debounce = 1

output hi   : float @ hw(\"o/hi\") with safe = 0.0
output odd  : bool  @ hw(\"o/odd\") with safe = false

machine m:
    initial RUN
    state RUN:
        loop:
            hi = s.max() if s.valid else 0.0
            odd = s.suspect

property low: always(hi < 40.0)
property clean: never(odd)
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    for name in ["low", "clean"] {
        let report = reports.iter().find(|r| r.name == name).expect("Eigenschaft");
        let Verdict::Violated { stimulus, .. } = &report.verdict else { panic!("{report:?}") };
        assert!(stimulus.contains(" in s ["), "{name}: {stimulus}");
    }
}

/// Ein Input zusammengesetzten Typs steht im Gegenbeispiel in seiner
/// Textform, und der Interpreter bestaetigt es.
#[test]
fn a_composite_input_counterexample_is_confirmed() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

enum Cmd: NONE, MOVE(dx: int in -100..100, dy: int in -100..100), STOP(hard: bool)

input  cmd  : Cmd @ hw(\"i/cmd\")
output move : int in -100..100 @ hw(\"o/move\") with safe = 0

machine m:
    initial RUN
    state RUN:
        loop:
            match cmd.or(NONE):
                case MOVE(dx, dy):
                    move = dx
                case _:
                    move = 0

property calm: never(move > 50)
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let Verdict::Violated { stimulus, .. } = &reports[0].verdict else { panic!("{:?}", reports[0]) };
    assert!(stimulus.contains("in cmd MOVE("), "{stimulus}");
}

/// Matrizen (3.11): Summe und Transponierte rechnet der Solver genau, und
/// der Interpreter bestaetigt sein Gegenbeispiel; `inv` sieht er
/// uninterpretiert, und ein Pfad, der einen Wert braucht, den sie nicht
/// annimmt, bleibt offen. Das Produkt pruefen die Vergleiche gegen den
/// Interpreter: Eine `fma`-Kette ueber einem freien Wert haelt z3 nicht in
/// einer Minute aus.
#[test]
fn a_matrix_sum_is_exact_and_its_functions_stay_open() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input  a : float in -10.0..10.0 @ hw(\"i/a\")
output y : float @ hw(\"o/y\") with safe = 0.0
output e : float @ hw(\"o/e\") with safe = 0.0

const M : mat<2, 2> = [[2.0, 1.0], [1.0, 3.0]]

machine m:
    initial RUN
    state RUN:
        loop:
            var d : mat<2, 2> = [[0.0, a], [0.0, 0.0]]
            var v : mat<2, 2> = M + d.transpose()
            y = v[1, 0]
            var s : mat<2, 2> = [[4.0, 1.0], [1.0, 4.0]]
            e = s.inv()[0, 0]

property small: never(y > 8.0)
property bounded: always(e < 1.0)
",
    );
    let model = encode(&p).expect("kodierbar");
    assert_eq!(model.uninterpreted, vec!["inv".to_string()]);
    let reports = prove(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let small = reports.iter().find(|r| r.name == "small").expect("small");
    let Verdict::Violated { stimulus, .. } = &small.verdict else { panic!("{small:?}") };
    assert!(stimulus.contains("in a "), "{stimulus}");
    let bounded = reports.iter().find(|r| r.name == "bounded").expect("bounded");
    let Verdict::Unproven { reason } = &bounded.verdict else { panic!("{bounded:?}") };
    assert!(reason.contains("`inv` uninterpretiert"), "{reason}");
}

/// Ein Job (4.5), der seine Dauer ueberschreitet, steht im Gegenbeispiel als
/// Aufzeichnung `job <maschine> <handle> done`, und der Interpreter
/// bestaetigt es.
#[test]
fn a_late_job_counterexample_is_confirmed() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

native job sha256(b: bytes<16>) -> bytes<32> with cost = 4000, stack = 640, duration = 25 ms, total

output slow : bool @ hw(\"o/slow\") with safe = false

machine m:
    var msg : bytes<16> = default
    initial RUN

    state RUN:
        sequence:
            job v = sha256(msg)
            until v.done timeout 50 ms -> SLOW
            -> DONE

    state SLOW:
        enter:
            slow = true

    state DONE:
        when false: -> RUN

property quick: never(slow)
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 8, &solver, 60).expect("Solver laeuft");
    let Verdict::Violated { stimulus, .. } = &reports[0].verdict else { panic!("{:?}", reports[0]) };
    assert!(stimulus.contains(" job m v done"), "{stimulus}");
}

/// Eine Native der kuratierten Menge (4.5) sieht der Solver wie eine
/// Funktion aus `libtaktm`: Was ihre Breite traegt, ist bewiesen; ein Pfad
/// ueber einen Wert, den die Pruefsumme nie annimmt, bleibt offen.
#[test]
fn a_native_proves_its_width_and_keeps_its_paths_open() {
    let Some(solver) = solver() else { return };
    let p = corpus_with(
        "20_native.takt",
        "property width: always(pruefsumme <= 4294967295)\nproperty magic: never(pruefsumme == 7)",
    );
    let model = encode(&p).expect("kodierbar");
    assert_eq!(model.uninterpreted, vec!["crc32".to_string()]);
    let reports = prove(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let width = reports.iter().find(|r| r.name == "width").expect("width");
    assert!(matches!(width.verdict, Verdict::Proven { .. }), "{width:?}");
    let magic = reports.iter().find(|r| r.name == "magic").expect("magic");
    let Verdict::Unproven { reason } = &magic.verdict else { panic!("{magic:?}") };
    assert!(reason.contains("`crc32` uninterpretiert"), "{reason}");
}

/// Ein Trigger im Modell (7.5): Der Solver findet die Zeile, auf die er
/// feuert, und der Interpreter bestaetigt das Gegenbeispiel. Ein kleiner
/// Strom ohne Capture: 65 mit acht Zeilen zu 64 Byte je Tick sprengt den
/// Speicher des Solvers, und eine Zahl im Muster kostet ihn Minuten.
#[test]
fn a_trigger_counterexample_is_confirmed() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

input  rx  : stream<line<12>> @ hw(\"u/rx\") with capacity = 2, max_rate = 100 Hz
output cut : bool @ hw(\"o/cut\") with safe = true

trigger on_go:
    when rx matches \"go\"
    then at event.t + 10 ms: cut = false
    bound 1 ms

machine m:
    initial ON
    state ON:
        enter:
            arm on_go
        when on_go.fired as f: -> DONE
    state DONE:
        when false: -> ON

property stays: never(cut == false)
",
    );
    let model = encode(&p).expect("kodierbar");
    let reports = prove(&model, &p, 3, &solver, 120).expect("Solver laeuft");
    let Verdict::Violated { stimulus, .. } = &reports[0].verdict else { panic!("{:?}", reports[0]) };
    assert!(stimulus.contains("in rx \"go\""), "{stimulus}");
}

/// `fft256` (4.5) ist je Wert eine Funktion ueber Fliesskommazahlen ihrer
/// Breite. Der Solver liest die Deklarationen fehlerfrei; ein Urteil ueber
/// 256 Funktionen mit je 256 Argumenten dauert Minuten (die Kongruenz ueber
/// die Schritte), darum steht hier keine Anfrage.
#[test]
fn the_spectrum_reaches_the_solver_as_float_functions() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:\n    language = 1\n    tick     = 10 ms\n\n\
         native fn fft256(x: [256] float) -> [256] float with cost = 8400, stack = 9000, total\n\n\
         output peak : float @ hw(\"o/peak\") with safe = 0.0\n\n\
         machine m:\n    var x : [256] float = default\n    var n : int in 0..9 = 0\n    initial RUN\n\n\
         \x20   state RUN:\n        loop:\n            n = (n + 1) % 10\n            x[n] = 1.0\n\
         \x20           var y = fft256(x)\n            peak = y[1]\n",
    );
    let model = encode(&p).expect("kodierbar");
    assert_eq!(model.uninterpreted, vec!["fft256".to_string()]);
    let text: String = takt_prove::export(&model, 1)
        .lines()
        .filter(|l| !l.starts_with("(check-sat)") && !l.starts_with("(get-value"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(text.contains("(declare-fun |native.fft256.255.256.Float64| (Float64"), "keine Funktion ueber Float64");
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("spectrum.smt2");
    std::fs::write(&file, &text).expect("Datei");
    let out = std::process::Command::new(solver.path().expect("Pfad")).arg(&file).output().expect("Solver");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(!said.contains("error"), "{said}");
}

/// Die Chunk-Natives (4.5) sind je Blatt des `Sha256Ctx` eine Funktion;
/// die Gesamtlaenge in 64 Bit hat keine Schranke ausser ihrer Breite.
/// Ein Digest ueber den Kontext ist ein Byte, mehr beweist der Solver nicht.
#[test]
fn the_chunk_natives_prove_their_width_and_keep_their_paths_open() {
    let Some(solver) = solver() else { return };
    let p = corpus_with(
        "39_sha256.takt",
        "property width: always(chunked <= 4294967295)\nproperty magic: never(chunked == 7)",
    );
    let model = encode(&p).expect("kodierbar");
    for f in ["sha256_init", "sha256_update", "sha256_final"] {
        assert!(model.uninterpreted.iter().any(|u| u == f), "{f}: {:?}", model.uninterpreted);
    }
    let reports = prove(&model, &p, 2, &solver, 60).expect("Solver laeuft");
    let width = reports.iter().find(|r| r.name == "width").expect("width");
    assert!(matches!(width.verdict, Verdict::Proven { .. }), "{width:?}");
    let magic = reports.iter().find(|r| r.name == "magic").expect("magic");
    let Verdict::Unproven { reason } = &magic.verdict else { panic!("{magic:?}") };
    assert!(reason.contains("`sha256_final`") && reason.contains("uninterpretiert"), "{reason}");
}

/// **Fliesskomma im Kegel, frei gemacht** (13.3, M11 Strang B2 Schritt 2):
/// `a` und `b` zaehlen gemeinsam, wenn `x > 1.0`; dass sie nie `3` und `5`
/// zugleich sind, ist wahr, aber nicht k-induktiv, und `x` liegt im Kegel.
/// Die Invariantensuche ersetzt den Vergleich ueber Fliesskomma durch eine
/// freie Variable und findet die Invariante `a == b` trotzdem.
#[test]
fn an_invariant_is_found_with_a_float_in_the_cone() {
    let Some(solver) = solver() else { return };
    let p = compile(
        "system:
    language = 1
    tick     = 10 ms

output y : int in 0..6 @ hw(\"o/y\") with safe = 0

machine m:
    var a : int in 0..6 = 0
    var b : int in 0..6 = 0
    var x : float = 0.0
    initial RUN
    state RUN:
        loop:
            x = x * 0.5 + 1.0
            if x > 1.0 and a < 6:
                a = a + 1
                b = b + 1
            check a != 3 or b != 5, \"nie\"
            y = a
",
    );
    let model = encode(&p).expect("kodierbar");
    let sites = classify(&model, &p, 3, &solver, 60).expect("Solver laeuft");
    let site = sites.iter().find(|s| s.kind == "check").expect("die Pruefstelle");
    assert_eq!(site.verdict, CheckVerdict::Unreachable { k: 0 }, "{}", site.text());
}
