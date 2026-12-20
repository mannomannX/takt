//! Die Abnahme von M4: Interpreter ≡ nativ (13.8, Satz 9.4.4).
//!
//! Jedes Korpusprogramm wird zweimal ausgefuehrt — einmal vom
//! Referenzinterpreter, einmal als uebersetztes Binaerprogramm — und die
//! Outputs muessen Zeichen fuer Zeichen gleich sein.
//!
//! **Die Tests ueberspringen sich ohne clang**, wie die uebrigen
//! LLVM-Tests: Der Compiler baut ueberall, die Abnahme laeuft dort, wo
//! die Werkzeugkette steht.

use takt_conformance::compare;
use takt_conformance::stimulus::Stimulus;
use takt_mir::program::Program;

mod common;

/// Die Programme der Abnahme: die Suite `vergleich` aus dem Manifest
/// (FB-378) und die Beispiele.
fn korpus() -> Vec<&'static str> {
    let mut out = takt_conformance::suites::programs("vergleich");
    out.extend(takt_conformance::suites::EXAMPLES);
    out
}

/// Wie viele Ticks die Einzeltests vergleichen: genug fuer ihre Fristen,
/// wenig genug, dass ein Fehlschlag noch zu lesen ist.
const TICKS: u64 = 60;

/// Je Gruppe aus [`GROUPS`] die Zahl ihrer Stellen in einer Spalte.
type Groups = &'static [(&'static str, usize)];

/// Eine Zeile von [`UNREACHED`]: das Programm, die sechs Zahlen und die
/// Gruppen der Spalten eins bis drei.
type Unreached = (&'static str, usize, usize, usize, usize, usize, usize, Groups, Groups, Groups);

/// Was ueber alle Laeufe eines Korpusprogramms unerreicht bleibt (M11
/// Schritt 29a; Coverage aus 13.2, [`takt_conformance::cases`]): Programm,
/// Uebergaenge, die kein Lauf nimmt und kein Beweis ausschliesst
/// (`<programm>.unfired`), Pruefstellen, die nie bestehen, und Pruefstellen,
/// an denen nie ein Fault kommt und die die Beweisdatei nicht als
/// unerreichbar fuehrt. Die Ratsche verlangt die Zahlen genau: Faellt eine
/// Stelle aus der Abdeckung, ist das ein Befund; kommt eine dazu, wird die
/// Zahl gesenkt. Was bleibt, liegt jenseits der Tiefe oder Frist des Solvers
/// ([`takt_conformance::paths`]) und hinter dem langen Lauf ohne Stimulus
/// ([`takt_conformance::paths::from_run`]), jenseits von
/// [`takt_conformance::cases::MAX_TICKS`] (`after 3 s` bei 50 us in
/// `11_foc_drive`, `after 7 d` in `sim/14_7`), in einem Programm, das
/// das Modell nicht kodiert, oder in einem, dessen Maschinen kein Teilmodell
/// haben und dessen Gesamtmodell der Solver nicht entscheidet (FB-604).
/// Die Spalten vier bis sechs zaehlen die Pruefstellen, die nie faulten
/// koennen, je Grund (13.2, `takt_interp::coverage::Silent`): `proven`,
/// `message`, `observe`. Sie stehen nicht in Spalte drei, und die Ratsche
/// haelt sie ebenso genau. Die letzten drei Spalten teilen die Spalten eins
/// bis drei nach dem Grund auf, der Gruppe aus [`GROUPS`] (FB-511 Schritt 5).
const UNREACHED: &[Unreached] = &[
    ("01_minimal.takt", 0, 0, 0, 0, 1, 0, &[], &[], &[]),
    ("02_units_and_data.takt", 0, 0, 2, 0, 1, 0, &[], &[], &[("Frist", 1), ("bewiesen, nicht nachgerechnet", 1)]),
    (
        "03_sequences_and_faults.takt",
        10,
        3,
        2,
        0,
        1,
        1,
        &[("nicht k-induktiv", 10)],
        &[("nicht k-induktiv", 3)],
        &[("nicht k-induktiv", 2)],
    ),
    (
        "04_blocks_and_multirate.takt",
        2,
        1,
        2,
        2,
        0,
        0,
        &[("Frist", 2)],
        &[("Frist", 1)],
        &[("Frist", 1), ("nicht k-induktiv", 1)],
    ),
    ("05_streams_and_protocol.takt", 3, 0, 7, 0, 0, 0, &[("Speicher", 3)], &[], &[("Speicher", 7)]),
    ("06_test_harness.takt", 2, 0, 0, 0, 0, 3, &[("nicht k-induktiv", 2)], &[], &[]),
    (
        "07_embedded_field.takt",
        13,
        3,
        8,
        0,
        1,
        0,
        &[("Frist", 13)],
        &[("Frist", 2), ("in einer Meldung", 1)],
        &[("Frist", 8)],
    ),
    (
        "11_foc_drive.takt",
        4,
        21,
        32,
        3,
        0,
        2,
        &[("Speicher", 4)],
        &[("Frist", 18), ("Range bewiesen", 3)],
        &[("Speicher", 32)],
    ),
    ("12_bitfields.takt", 1, 0, 2, 1, 0, 0, &[("Frist", 1)], &[], &[("Frist", 2)]),
    ("13_framing.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("13_protocol_analysis.takt", 0, 0, 6, 3, 0, 0, &[], &[], &[("Frist", 6)]),
    ("17_nested.takt", 2, 0, 0, 0, 1, 0, &[("Fragment", 2)], &[], &[]),
    ("18_blocks.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("23_patterns.takt", 0, 0, 3, 0, 0, 0, &[], &[], &[("Speicher", 3)]),
    ("24_send_has.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("Speicher", 1)]),
    ("26_samples.takt", 0, 0, 1, 1, 0, 0, &[], &[], &[("Frist", 1)]),
    ("27_every.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("nicht k-induktiv", 1)]),
    ("28_scheduled.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("Zeitschranke", 1)]),
    ("35_persist.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("36_int_units.takt", 0, 0, 4, 1, 0, 0, &[], &[], &[("Frist", 3), ("bewiesen, nicht nachgerechnet", 1)]),
    ("37_follows.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("nicht k-induktiv", 1)]),
    ("41_tunables.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("42_map.takt", 0, 0, 1, 1, 0, 0, &[], &[], &[("Frist", 1)]),
    ("43_sent.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("44_campaign.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    (
        "45_journal_cut.takt",
        14,
        2,
        26,
        0,
        0,
        0,
        &[("ohne Teilmodell", 14)],
        &[("ohne Teilmodell", 2)],
        &[("ohne Teilmodell", 26)],
    ), // FB-604: ohne Teilmodell keine Pfade des Solvers
    ("46_matrices.takt", 0, 0, 28, 0, 0, 0, &[], &[], &[("Speicher", 27), ("bewiesen, nicht nachgerechnet", 1)]),
    ("47_monitors.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("jenseits MAX_TICKS", 1)]),
    ("49_record_streams.takt", 0, 0, 2, 0, 0, 0, &[], &[], &[("Speicher", 2)]),
    ("51_text_into_bytes.takt", 0, 0, 1, 2, 0, 0, &[], &[], &[("Frist", 1)]),
    ("52_padding_fields.takt", 0, 0, 0, 3, 0, 0, &[], &[], &[]),
    (
        "53_stream_kinds.takt",
        1,
        0,
        3,
        2,
        0,
        0,
        &[("bewiesen, nicht nachgerechnet", 1)],
        &[],
        &[("Frist", 2), ("Fragment", 1)],
    ),
    ("54_inout.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("55_frames_with_bytes.takt", 0, 0, 1, 3, 0, 0, &[], &[], &[("Speicher", 1)]),
    ("57_persist_often.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("58_persist_alert.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("59_persist_idle.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("61_requirements.takt", 1, 3, 2, 0, 0, 0, &[("Fragment", 1)], &[("Fragment", 3)], &[("Fragment", 2)]),
    ("62_type_generics.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("68_uart_port.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("Frist", 1)]),
    ("69_qp_box.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("Frist", 1)]),
    ("70_padded_record.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("71_places.takt", 0, 0, 6, 1, 0, 0, &[], &[], &[("Frist", 6)]),
    ("72_handler_levels.takt", 0, 0, 0, 6, 0, 0, &[], &[], &[]),
    ("73_after_levels.takt", 0, 0, 4, 0, 0, 0, &[], &[], &[("nicht k-induktiv", 3), ("jenseits MAX_TICKS", 1)]),
    ("74_instance_index.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("75_implicit_checks.takt", 0, 0, 0, 6, 0, 0, &[], &[], &[]),
    ("76_stream_views.takt", 0, 0, 3, 9, 0, 0, &[], &[], &[("Frist", 3)]),
    ("77_float_faults.takt", 0, 0, 2, 0, 0, 0, &[], &[], &[("Frist", 2)]),
    ("78_length_guards.takt", 0, 0, 0, 7, 0, 0, &[], &[], &[]),
    ("79_byte_literals.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("80_payload_variants.takt", 0, 0, 1, 3, 0, 0, &[], &[], &[("Frist", 1)]),
    ("81_persist_variants.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("83_durations.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("84_defaults.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("85_observe_invalid.takt", 0, 0, 0, 1, 1, 3, &[], &[], &[]),
    ("86_units.takt", 0, 0, 9, 2, 0, 0, &[], &[], &[("Speicher", 9)]),
    (
        "87_fault_kinds.takt",
        0,
        1,
        8,
        4,
        0,
        0,
        &[],
        &[("unbestaetigt", 1)],
        &[("Frist", 1), ("bewiesen, nicht nachgerechnet", 1), ("nicht k-induktiv", 6)],
    ),
    ("88_capture_segments.takt", 3, 0, 2, 7, 0, 0, &[("bewiesen, nicht nachgerechnet", 3)], &[], &[("Fragment", 2)]),
    ("89_fault_paths.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("90_abort.takt", 0, 0, 0, 5, 0, 0, &[], &[], &[]),
    ("91_subnormals.takt", 0, 0, 4, 0, 0, 0, &[], &[], &[("Frist", 4)]),
    ("92_idle_streams.takt", 1, 0, 1, 3, 0, 0, &[("Speicher", 1)], &[], &[("Speicher", 1)]),
    ("93_confirmations.takt", 0, 0, 0, 3, 0, 0, &[], &[], &[]),
    ("94_float_ranges.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("95_boundary_ranges.takt", 0, 0, 0, 3, 0, 0, &[], &[], &[]),
    ("96_record_outputs.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("97_fast_math.takt", 0, 0, 2, 3, 0, 0, &[], &[], &[("Speicher", 2)]),
    (
        "98_last_fault.takt",
        0,
        5,
        2,
        2,
        0,
        0,
        &[],
        &[("faultet stets", 3), ("Range bewiesen", 2)],
        &[("bewiesen, nicht nachgerechnet", 1), ("nicht k-induktiv", 1)],
    ),
    ("100_dispatch.takt", 0, 0, 1, 7, 0, 0, &[], &[], &[("Speicher", 1)]),
    ("101_correct_math.takt", 0, 0, 2, 3, 0, 0, &[], &[], &[("Speicher", 2)]),
    ("102_correct_math_f32.takt", 0, 0, 2, 3, 0, 0, &[], &[], &[("Frist", 2)]),
    ("103_math_domains.takt", 0, 0, 1, 0, 0, 0, &[], &[], &[("Frist", 1)]),
    ("104_linear_has.takt", 0, 0, 0, 5, 0, 0, &[], &[], &[]),
    ("105_subnormals_f32.takt", 0, 0, 5, 0, 0, 0, &[], &[], &[("Frist", 5)]),
    ("106_machine_handler.takt", 0, 0, 0, 2, 0, 0, &[], &[], &[]),
    ("107_cancel_and_pulse.takt", 0, 0, 1, 1, 0, 0, &[], &[], &[("Zeitschranke", 1)]),
    ("108_singular_solve.takt", 0, 0, 3, 0, 0, 0, &[], &[], &[("Frist", 3)]),
    ("109_narrow_bounds.takt", 0, 0, 0, 3, 0, 0, &[], &[], &[]),
    (
        "110_journal_log.takt",
        17,
        3,
        44,
        1,
        0,
        0,
        &[("ohne Teilmodell", 17)],
        &[("ohne Teilmodell", 3)],
        &[("ohne Teilmodell", 44)],
    ), // FB-604: ohne Teilmodell keine Pfade des Solvers
    ("111_assign_mul.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("112_assign_div.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("113_case_ranges.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("115_affine_unit.takt", 0, 0, 2, 0, 0, 0, &[], &[], &[("Frist", 2)]),
    ("116_sequence_timeout.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("117_many_text_handlers.takt", 0, 2, 1, 2, 0, 0, &[], &[("Frist", 1), ("Range bewiesen", 1)], &[("Speicher", 1)]),
    ("118_tx_idle.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("120_port_writes.takt", 0, 0, 0, 4, 0, 0, &[], &[], &[]),
    ("122_owner_reads_instance.takt", 0, 0, 0, 1, 0, 0, &[], &[], &[]),
    ("123_fifo_port.takt", 0, 0, 0, 9, 0, 0, &[], &[], &[]),
    (
        "124_port_test.takt",
        8,
        0,
        10,
        6,
        0,
        0,
        &[("Frist", 5), ("nicht k-induktiv", 2), ("Speicher", 1)],
        &[],
        &[("Speicher", 3), ("Frist", 4), ("ausserhalb beweiser", 2), ("Zeitschranke", 1)],
    ),
    ("sim/12_7/program.takt", 0, 0, 1, 1, 0, 0, &[], &[], &[("bewiesen, explizit", 1)]),
    (
        "sim/14_7/program.takt",
        10,
        6,
        22,
        0,
        4,
        0,
        &[("Frist", 6), ("Speicher", 4)],
        &[("Frist", 3), ("in einer Meldung", 3)],
        &[("Frist", 19), ("Speicher", 3)],
    ),
];

/// Die Gruppen des Unerreichten in [`UNREACHED`], mit ihrem Grund (FB-511):
/// die Einordnung des Solvers und was Schritt 3 an den Stellen fand, die
/// k-Induktion nicht schliesst (FB-613). Spalte drei aus Schritt 1
/// (`solver.yml`, Lauf 38188098609; fuer `11_foc_drive`, `46_matrices` nach
/// Schritt 2 Lauf 38199208294), die Spalten eins und zwei aus Schritt 5
/// (Lauf 38320013325, fuer `02_units_and_data`, `sim/12_7` und `sim/14_7`
/// nach FB-617 und FB-618 die Laeufe 38319891273 und 38336280659). Eine
/// Stelle hat die Gruppe ihrer tiefsten Anfrage; was kein Modell fuehrt,
/// hat den Grund dafuer. Was die Einordnung bewies, fuehren seit Schritt 4
/// die Beweisdateien und `.unfired`; die Gruppen mit „bewiesen“ sagen,
/// warum eine solche Stelle noch hier steht.
const GROUPS: &[(&str, &str)] = &[
    ("Speicher", "z3 braucht mehr als 6 GB, schon mit k = 1 oder in der Tiefe (FB-612)"),
    ("Frist", "der Solver entscheidet sie in 60 s nicht"),
    ("ohne Teilmodell", "keine Maschine laesst sich allein kodieren, das Gesamtmodell entscheidet z3 nicht (FB-604)"),
    (
        "bewiesen, nicht nachgerechnet",
        "die Einordnung bewies sie (Tiefe 10 oder 20 oder Spacer, 6 GB); die Pfade des Solvers (Tiefe 5, 60 s, \
         4 GB) bestaetigen es nicht, Beweisdatei und `.unfired` fuehren sie darum nicht (FB-511 Schritt 4)",
    ),
    (
        "bewiesen, explizit",
        "ein bewiesen unerreichbarer `check`; die Beweisdatei fuehrt nur implizite Pruefungen (13.3)",
    ),
    (
        "ausserhalb beweiser",
        "bewiesen unerreichbar; das Programm steht nicht in der Suite `beweiser` (Manifest), Beweisdateien \
         hat es keine",
    ),
    (
        "nicht k-induktiv",
        "kein Pfad bis Tiefe 20 und im langen Lauf, der Induktionsschritt bleibt offen; meist verdeckt ein \
         frueherer Fault derselben Maschine die Stelle (FB-613, Schritt 2), oder sie liegt tiefer als BMC und \
         Laeufe (FB-803)",
    ),
    (
        "Fragment",
        "Induktionsschritt offen; die Invariantensuche macht frei, was ausserhalb ihres Fragments liegt \
         (Fliesskomma, Bitoperationen, Wickelung), und sieht dann einen Pfad, der an einer freien Variable \
         liegen kann (13.3)",
    ),
    (
        "Range bewiesen",
        "eine bewiesene Range (13.2 `proven`), die Modell und Codegen nicht pruefen: Sie besteht, sobald ihr \
         Ausdruck ohne Fault ausgewertet ist, und das ist er in keinem Lauf",
    ),
    (
        "in einer Meldung",
        "in der Meldung eines `check` (13.2 `message`), die erst beim Verletzen entsteht; der `check` faultet in \
         keinem Lauf",
    ),
    ("faultet stets", "bewiesen: jede Auswertung faultet, die Stelle besteht in keinem Lauf"),
    (
        "unbestaetigt",
        "der Solver fand einen Pfad, den der Interpreter nicht geht: `inv` und `sha256` sieht er uninterpretiert \
         (13.3)",
    ),
    ("jenseits MAX_TICKS", "erreichbar, aber erst nach `cases::MAX_TICKS` Ticks (FB-613)"),
    (
        "Zeitschranke",
        "`at now + d` laeuft erst nach 2^63 ns ueber, nach 292 Jahren; ohne Annahme kein Beweis (13.3, FB-614)",
    ),
];

/// **Alles Unerreichte hat einen Grund** (FB-511 Schritt 5): Die Gruppen
/// einer Zeile von [`UNREACHED`] stehen in [`GROUPS`] und zaehlen zusammen
/// ihre Spalte — Uebergaenge, nie bestandene und nie verletzte
/// Pruefstellen; jede Gruppe kommt vor. Dass die Zahlen stimmen, haelt
/// `the_three_executors_agree` gegen die Coverage.
#[test]
fn every_unreached_item_has_a_group() {
    let mut failed = Vec::new();
    for &(name, transitions, passes, faults, _, _, _, g1, g2, g3) in UNREACHED {
        for (column, count, groups) in [(1, transitions, g1), (2, passes, g2), (3, faults, g3)] {
            let sum: usize = groups.iter().map(|(_, n)| n).sum();
            if sum != count {
                failed.push(format!("{name}: die Gruppen der Spalte {column} zaehlen {sum}, die Spalte {count}"));
            }
            for (group, n) in groups {
                if !GROUPS.iter().any(|(g, _)| g == group) {
                    failed.push(format!("{name}: `{group}` ist keine Gruppe aus `GROUPS`"));
                }
                if *n == 0 || groups.iter().filter(|(g, _)| g == group).count() > 1 {
                    failed.push(format!("{name}, Spalte {column}: `{group}` ohne Stelle oder doppelt"));
                }
            }
        }
    }
    for (group, _) in GROUPS {
        let used = |row: &Unreached| [row.7, row.8, row.9].iter().any(|gs| gs.iter().any(|(g, _)| g == group));
        if !UNREACHED.iter().any(used) {
            failed.push(format!("`{group}` kommt in keiner Zeile vor"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

fn corpus(name: &str) -> Program {
    let path = format!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus-try/{}"), name);
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let options = takt_sema::Options {
        policy: takt_diag::Policy::default(),
        build: takt_sema::Build::Sim,
        profile: None,
        ..Default::default()
    };
    // M11 Schritt 28c: mit den Beweisen des Solvers — der Codegen laesst die
    // bewiesenen Pruefungen aus, der Interpreter prueft sie weiter.
    let out = takt_sema::compile_with(&src, &options, takt_conformance::paths::proof(name).as_ref());
    let errors: Vec<String> = out.diagnostics.iter().filter(|d| d.is_error()).map(|d| format!("{d}")).collect();
    assert!(errors.is_empty(), "{name}:\n{}", errors.join("\n"));
    out.program.unwrap_or_else(|| panic!("{name}: kein Programm"))
}

/// Fuehrt dasselbe Programm im Interpreter aus.
fn run_interpreted(p: &Program) -> String {
    interpret(p, TICKS).trace.render()
}

/// Der Lauf des Interpreters ueber `ticks` Ticks ohne Eingaben.
fn interpret(p: &Program, ticks: u64) -> takt_interp::RunResult {
    let options = takt_interp::RunOptions { ticks, profile: None, order_seed: None, ..Default::default() };
    takt_interp::run(p, &takt_interp::Trace::default(), &options).unwrap_or_else(|e| panic!("Interpreter: {e:?}"))
}

/// **Zwei Laeufe desselben Programms bauen nebeneinander** (KON1-007): Die
/// Abnahme laeuft im selben Testbinary parallel ueber dieselben Programme.
/// Jeder Lauf baut in seinem eigenen Verzeichnis; teilten sie eines, raeumte
/// der eine dem anderen die Dateien weg oder ueberschriebe sein Binary. Die
/// Laeufe unterscheiden sich in der Tickzahl, und jeder endet an seiner.
#[test]
fn two_runs_of_the_same_program_build_side_by_side() {
    let Some(clang) = common::clang() else { return };
    let name = "56_idle_timer.takt";
    let p = corpus(name);
    let start = std::sync::Barrier::new(4);
    let traces: Vec<(u64, Result<String, String>)> = std::thread::scope(|s| {
        let runs: Vec<_> = [TICKS, TICKS / 2, TICKS, TICKS / 2]
            .into_iter()
            .map(|ticks| {
                let (clang, p, start) = (&clang, &p, &start);
                s.spawn(move || {
                    start.wait();
                    (ticks, common::run_native_all(clang, p, name, ticks))
                })
            })
            .collect();
        runs.into_iter().map(|r| r.join().expect("Faden")).collect()
    });
    let f32s = takt_conformance::run::f32_outputs(&p);
    for (ticks, trace) in traces {
        let trace = trace.unwrap_or_else(|e| panic!("{ticks} Ticks: kein Lauf:\n{e}"));
        let last = trace.lines().filter_map(|l| l.strip_prefix("t=")?.split_once(' ')?.0.parse::<u64>().ok()).max();
        assert!(last <= Some(ticks), "{ticks} Ticks: der Lauf nahm das Binary des anderen:\n{trace}");
        let widened = takt_conformance::run::widen_f32(&interpret(&p, ticks).trace.render(), &f32s);
        let diffs = compare(&widened, &trace);
        assert!(diffs.is_empty(), "{ticks} Ticks: {diffs:?}");
    }
}

/// **Die Zeitzeile nennt den Tick des Traces und steht an seinem Ende**
/// (grammar/trace.md T1 und T5, FB-687): Ein Ausgang aendert sich in jedem
/// Tick; je Tick 1 bis 5 steht `t=<k> time` nach allen anderen Zeilen von
/// Tick `k` und vor denen von Tick `k + 1`. Der Kern schrieb die Zeile mit
/// seiner Grenze `k - 1` und vor den Ausgaben.
#[test]
fn the_time_line_names_the_tick_of_the_trace() {
    let Some(clang) = common::clang() else { return };
    let src = "system:\n    language = 1\n    tick     = 10 ms\n\n\
               output n : int in 0..99 @ hw(\"o/n\") with safe = 0\n\n\
               machine m:\n    var count : int in 0..99 = 0\n    initial RUN\n\n\
               \x20   state RUN:\n        loop:\n            count = count + 1\n            n = count\n";
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(src, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let native = common::run_native_all(&clang, &p, "time_line", 5).unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<&str> = native.lines().map(str::trim_end).collect();
    let tick_of = |l: &str| l.strip_prefix("t=")?.split_once(' ')?.0.parse::<u64>().ok();
    for k in 1..=5u64 {
        let head = format!("t={k} time ");
        let at = lines.iter().position(|l| l.starts_with(&head)).unwrap_or_else(|| panic!("ohne `{head}`:\n{native}"));
        assert!(lines[..at].iter().all(|l| tick_of(l).is_none_or(|t| t <= k)), "Tick {k} zu spaet:\n{native}");
        assert!(lines[at + 1..].iter().all(|l| tick_of(l).is_none_or(|t| t > k)), "Tick {k} zu frueh:\n{native}");
    }
}

/// Wie viele Ticks der Kern nach dem Tick `tick` schlief: die Zeitzeile des
/// Ticks (`t=<tick> time ... slept=<n>`, `testhost::reached`).
fn slept_after(trace: &str, tick: u64) -> Option<u64> {
    let head = format!("t={tick} time ");
    trace
        .lines()
        .find_map(|l| l.strip_prefix(&head)?.split_whitespace().find_map(|w| w.strip_prefix("slept="))?.parse().ok())
}

/// **Ein voller Wake-Strom haelt auch den erzeugten Code wach** (9.9
/// Konjunkt 3, FB-334): Die Maschine laeuft alle 5 ms und schlaeft bis zu
/// ihrer Frist in Tick 20. Die Glocke laeutet in Tick 3; der Rahmen
/// schlaeft bis davor, bleibt dann wach, solange das Element im Fenster
/// steht, und die Maschine sieht es in Tick 5 wie im Interpreter. Schliefe
/// er trotz vollem Fenster, saehe sie es erst nach der Frist.
#[test]
fn a_full_wake_window_keeps_the_native_system_awake() {
    let Some(clang) = common::clang() else { return };
    let src = "system:\n    language = 1\n    tick = 1 ms\n\n\
               input  bell : stream<u8> @ hw(\"bus/bell\") with capacity = 8, max_rate = 200 Hz, wake = true\n\
               output led  : bool @ hw(\"ui/led\") with safe = false\n\n\
               machine m every 5 ms:\n    initial WAIT\n\n    state WAIT idle:\n        when bell as e: -> RUN\n\
               \x20       after 20 ms: -> RUN\n\n    state RUN:\n        enter:\n            led = true\n\
               \x20       after 1 ms: -> WAIT\n";
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(src, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let stimulus = takt_interp::Trace::parse("t=3 in bell 7\n").expect("Stimulus");
    let native =
        common::run_native_all_with(&clang, &p, "wake_window", 30, &Stimulus::from_trace(&stimulus).expect("Stimulus"))
            .unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: 30, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();
    assert!(interpreted.contains("t=5 out led true"), "{interpreted}");
    assert_eq!(slept_after(&native, 1), Some(1), "bis vor die Lieferung geschlafen:\n{native}");
    for tick in [3, 4] {
        assert_eq!(slept_after(&native, tick), Some(0), "Tick {tick} wach mit vollem Fenster:\n{native}");
    }
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// `now` an der Grenze von `Duration` (3.3, FB-614): `now` und
/// `time_in_state` in einer Maschine, in einer zweiten `now + 1 ns` an der
/// Grenze und ein Fault-Ziel, das `last_fault.tick` ausgibt, dazu ein
/// Laufzeitmonitor ueber `now`. Die Sema laesst Ticks bis 1 s
/// zu (1.3); damit laege die Grenze nach 9,2 · 10^9 Ticks. Der Test setzt T0
/// darum in der MIR auf 30 000 Tage ([`LIMIT_TICK_NS`]): Im Tick 4 laege die
/// Dauer seit dem Start ueber 2^63 − 1 ns. Kein `after` und kein `every`,
/// nichts also, was die Sema aus T0 vorausgerechnet haette.
const AT_THE_LIMIT: &str = "system:
    language = 1
    tick     = 1 s

output clock : Duration @ hw(\"o/clock\") with safe = 0 s
output since : Duration @ hw(\"o/since\") with safe = 0 s
output stamp : int @ hw(\"o/stamp\") with safe = 0
output late  : Duration @ hw(\"o/late\") with safe = 0 s

machine m:
    initial RUN

    state RUN:
        loop:
            clock = now
            since = time_in_state

machine n:
    fault -> REPORT
    initial RUN

    state RUN:
        loop:
            if now > 100000 d:
                late = now + 1 ns

    state REPORT:
        enter:
            stamp = last_fault.tick

property forward: never(now < 0 s) with monitor = true
";

/// 30 000 Tage in Nanosekunden.
const LIMIT_TICK_NS: i64 = 30_000 * 86_400 * 1_000_000_000;

/// **`now` bleibt an der Grenze von `Duration` stehen, auch im erzeugten
/// Code** (3.3, FB-614): Der Rahmen saettigt `now`, der erzeugte Code
/// `time_in_state` und das `now` des Monitors, und `now + 1 ns` faultet im
/// selben Tick wie im Interpreter. Vorher rechnete der Rahmen `tick * T0`
/// als `long long`, ein Ueberlauf und in C undefiniert, und der Monitor sah
/// eine negative Zeit.
///
/// Vier Ticks: Der Produktrahmen rechnet Tick `k` an der Grenze `k - 1` des
/// Kerns, und dessen Zeitachse endet bei 2^63 − 1 ns. Tick 4 liegt bei 3 · T0
/// noch darauf, Tick 5 nicht mehr (FB-694).
#[test]
fn now_stops_at_the_largest_duration_in_the_generated_code() {
    let Some(clang) = common::clang() else { return };
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(AT_THE_LIMIT, &options);
    let mut p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    p.config.tick = LIMIT_TICK_NS;
    let options = takt_interp::RunOptions { ticks: 4, ..Default::default() };
    let interpreted = takt_interp::run(&p, &takt_interp::Trace::default(), &options).expect("Lauf").trace.render();
    for line in [
        "t=4 out clock 9223372036854775807 ns",
        "t=4 out since 9223372036854775807 ns",
        "t=4 fault n Arithmetic(Overflow)",
        "t=4 out stamp 4",
    ] {
        assert!(interpreted.contains(line), "`{line}` fehlt:\n{interpreted}");
    }
    assert!(!interpreted.contains("violated"), "{interpreted}");
    let native = common::run_native_all(&clang, &p, "at_the_limit", 4).unwrap_or_else(|e| panic!("{e}"));
    if let Some(e) = disagreement("AT_THE_LIMIT", "Interpreter", &interpreted, "nativ", &native) {
        panic!("{e}");
    }
}

/// **Ein laufender Job haelt auch den erzeugten Code wach** (9.9 Konjunkt
/// 5, 4.5): Der Job startet in Tick 0 und laeuft weiter, als die Maschine
/// in den `idle`-Zustand wechselt; fertig ist er in Tick 3. Sein Handle ist
/// dort nicht mehr sichtbar (SC-22 verbietet eine Sequenz im `idle`), also
/// zeigt sich das Konjunkt nur am Schlaf: keiner bis Tick 3, danach bis
/// zur Frist.
#[test]
fn a_running_job_keeps_the_native_system_awake() {
    let Some(clang) = common::clang() else { return };
    let src = "system:\n    language = 1\n    tick = 1 ms\n\n\
               native job sha256(b: bytes<64>) -> bytes<32> with cost = 60000, stack = 640, duration = 3 ms, total\n\n\
               output ready : bool @ hw(\"o/ready\") with safe = false\n\n\
               machine m:\n    var msg : bytes<64> = default\n    initial START\n\n\
               \x20   state START:\n        enter:\n            job v = sha256(msg)\n        when true: -> REST\n\n\
               \x20   state REST idle:\n        after 20 ms: -> DONE\n\n\
               \x20   state DONE:\n        enter:\n            ready = true\n";
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(src, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let native = common::run_native_all(&clang, &p, "running_job", 30).unwrap_or_else(|e| panic!("{e}"));
    for tick in [1, 2] {
        assert_eq!(slept_after(&native, tick), Some(0), "Tick {tick} wach mit laufendem Job:\n{native}");
    }
    assert!(slept_after(&native, 3).is_some_and(|n| n > 0), "nach dem Job geschlafen:\n{native}");
    let options = takt_interp::RunOptions { ticks: 30, ..Default::default() };
    let interpreted = takt_interp::run(&p, &takt_interp::Trace::default(), &options).expect("Lauf").trace.render();
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **Eine Zeile hinter dem Lauf erreicht keinen Ausfuehrer** (12.5,
/// FB-620): Der Lauf hat vier Ticks, der Stimulus verlangt in Tick 6 einen
/// Abbruch. Der Interpreter rechnet bis Tick 4 und liest die Zeile nie.
/// Vorher rechnete der Testwirt bis zur letzten Zeile des Stimulus, und
/// der Vergleich meldete den Zaehler der Ticks 5 und 6 als Abweichung.
#[test]
fn a_stimulus_line_behind_the_run_reaches_no_executor() {
    let Some(clang) = common::clang() else { return };
    let src = "system:\n    language = 1\n    tick = 1 ms\n\n\
               output count : int @ hw(\"o/count\") with safe = 0\n\n\
               machine m:\n    var n : int in 0..1000 = 0\n    initial RUN\n\n\
               \x20   state RUN:\n        loop:\n            n = (n + 1) % 1000\n            count = n\n";
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(src, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let stimulus = takt_interp::Trace::parse("t=6 abort\n").expect("Stimulus");
    let options = takt_interp::RunOptions { ticks: 4, inputs: true, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();
    let inputs = Stimulus::from_trace(&stimulus).expect("Stimulus");
    let native =
        common::run_native_all_with(&clang, &p, "behind_the_run", 4, &inputs).unwrap_or_else(|e| panic!("{e}"));
    for (who, trace) in [("Interpreter", &interpreted), ("nativ", &native)] {
        let reached = |tick: u64| trace.lines().any(|l| l.starts_with(&format!("t={tick} ")));
        assert!(reached(4), "{who} erreicht Tick 4 nicht:\n{trace}");
        assert!(!reached(5) && !reached(6), "{who} rechnet hinter dem Lauf:\n{trace}");
    }
    if let Some(e) = disagreement("BEHIND_THE_RUN", "Interpreter", &interpreted, "nativ", &native) {
        panic!("{e}");
    }
}

/// Was eine Spalte des Vergleichs nicht rechnet, je Programm, Lauf und
/// Spalte, mit Grund. Die Liste ist eine Ratsche wie [`UNREACHED`]: Eine neue
/// Luecke scheitert ebenso wie eine, die es nicht mehr gibt. Ein Programm
/// ausserhalb der Suite `beweiser` nennt seinen Grund im Manifest.
const GAPS: &[(&str, &str, &str, &str)] = &[
    ("40_jobs.takt", "pfad uebergang-RUN_S0__FAILED__848", "nativ", JOB_RECORD),
    ("40_jobs.takt", "stimulus", "nativ", JOB_RECORD),
    ("87_fault_kinds.takt", "pfad uebergang-RUN_S1__FAILED__3270", "nativ", JOB_RECORD),
];

/// Eine aufgezeichnete Job-Fertigstellung spielt der Rahmen nicht nach (4.5).
const JOB_RECORD: &str = "eine aufgezeichnete Job-Fertigstellung spielt der Rahmen nicht nach";

/// **Die Abnahme: ein Vergleich, drei Ausfuehrer** (Satz 9.4.4, M11
/// Schritte 28, 29). Je Korpusprogramm und Lauf ([`takt_conformance::cases`])
/// rechnen Interpreter, erzeugter Code und Modell denselben Stimulus, und
/// derselbe Vergleich urteilt ueber jedes Paar. Der erzeugte Code laeuft im
/// Produktrahmen mit dem Kern des SDK, den Stimulus als Testtreiber (M11
/// Schritt 9, [`takt_conformance::testhost`]); was dort keinen Weg hat,
/// nennt [`GAPS`].
///
/// **Der Schlaf ist unsichtbar** (Satz 9.9.1, KON1-036): Der Produktrahmen
/// schlaeft, wo der Kern es darf, der Interpreter nie; kann jede Maschine
/// eines Programms schlafen, hat der Kern im stillen Lauf auch geschlafen. Zwischen Interpreter und
/// Modell gilt der strengere Zeile fuer Zeile (`takt_prove::mismatches`),
/// der auch Zustaende und `pub var` sieht. Ueber alle Laeufe ist erreicht,
/// was [`UNREACHED`] nicht zaehlt. Die Programme verteilen sich auf Faeden;
/// ein Kern bleibt frei.
#[test]
fn the_three_executors_agree() {
    let Some(clang) = common::clang() else { return };
    let modelled = takt_conformance::suites::programs("beweiser");
    let queue = std::sync::Mutex::new(korpus());
    let done = std::sync::Mutex::new(Vec::new());
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..(cores - 1).clamp(1, 4) {
            let worker = || {
                loop {
                    let next = queue.lock().expect("Warteschlange").pop();
                    let Some(name) = next else { break };
                    let outcome = compare_program(&clang, name, modelled.contains(&name));
                    done.lock().expect("Ergebnisse").push((name, outcome));
                }
            };
            // Kodierung und Sema gehen tief: 64 MiB Stapel je Faden.
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(scope, worker).expect("Faden");
        }
    });
    let mut done = done.into_inner().expect("Ergebnisse");
    done.sort_by_key(|(name, _)| korpus().iter().position(|n| n == name));
    let mut failed = Vec::new();
    let mut gaps = Vec::new();
    for (name, outcome) in done {
        failed.extend(outcome.failed);
        gaps.extend(outcome.gaps.into_iter().map(|(label, column, why)| (name, label, column, why)));
    }
    let expected: Vec<(&str, &str, &str)> = GAPS.iter().map(|&(n, l, c, _)| (n, l, c)).collect();
    let found: Vec<(&str, &str, &str)> = gaps.iter().map(|(n, l, c, _)| (*n, l.as_str(), *c)).collect();
    for (n, l, c, why) in &gaps {
        if !expected.contains(&(*n, l.as_str(), *c)) {
            failed.push(format!("{n} ({l}): die Spalte `{c}` rechnet nicht, `GAPS` nennt das nicht: {why}"));
        }
    }
    for (n, l, c) in expected.iter().filter(|g| !found.contains(g)) {
        failed.push(format!("{n} ({l}): die Spalte `{c}` rechnet wieder, `GAPS` nennt noch eine Luecke"));
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

/// Was der Vergleich eines Korpusprogramms ergab.
#[derive(Default)]
struct Outcome {
    /// Die Abweichungen, je eine Meldung.
    failed: Vec<String>,
    /// Lauf, Spalte und Grund je Spalte, die nicht rechnete.
    gaps: Vec<(String, &'static str, String)>,
}

/// Rechnet jeden Lauf des Programms `name` durch Interpreter, erzeugten Code
/// und — mit `modelled` — das Modell und haelt die Abdeckung ueber alle
/// Laeufe gegen [`UNREACHED`].
fn compare_program(clang: &takt_llvm::toolchain::Clang, name: &'static str, modelled: bool) -> Outcome {
    let mut out = Outcome::default();
    let p = corpus(name);
    let model = modelled
        .then(|| takt_prove::encode(&p).unwrap_or_else(|e| panic!("{name} steht in der Suite `beweiser`: {}", e.what)));
    let f32s = takt_conformance::run::f32_outputs(&p);
    let mut coverage = takt_interp::Coverage::default();
    for case in takt_conformance::cases::cases(name, &p) {
        let run = format!("{name} ({}, {} Ticks)", case.label, case.ticks);
        // Bricht der Lauf ab (Speicher, Stapel), nennt das Protokoll den Lauf.
        eprintln!("{run}");
        let stimulus = takt_interp::Trace::parse(&case.stimulus).expect("Stimulus");
        let options = takt_interp::RunOptions { ticks: case.ticks, inputs: true, ..Default::default() };
        let result = takt_interp::run(&p, &stimulus, &options).unwrap_or_else(|e| panic!("{run}: {e:?}"));
        coverage.merge(&result.coverage);
        let interpreted = result.trace.render();
        let widened = takt_conformance::run::widen_f32(&interpreted, &f32s);
        // Alle Maschinen, in Schrittordnung (7.2): Ψ-Lesevorgaenge und
        // `follows` gibt es nur zwischen Maschinen.
        let native = Stimulus::from_trace(&stimulus)
            .and_then(|inputs| common::run_native_all_with(clang, &p, name, case.ticks, &inputs));
        match &native {
            Ok(native) => out.failed.extend(disagreement(&run, "Interpreter", &widened, "nativ", native)),
            Err(e) => out.gaps.push((case.label.clone(), "nativ", e.lines().next().unwrap_or_default().to_string())),
        }
        // 9.9: Eine Maschine ohne `idle`-Zustand haelt das System wach.
        let sleepy = p.machines.iter().all(|m| m.states.iter().any(|s| s.idle));
        if let Ok(native) = &native
            && case.label == "still"
            && sleepy
            && !native.lines().filter_map(|l| l.split_once(" slept=")).any(|(_, n)| n.trim() != "0")
        {
            out.failed.push(format!("{run}: jede Maschine kann schlafen, und der Kern schlief nie"));
        }
        // Verstoesse gegen den Treibervertrag liegen vor dem Rand, den das
        // Modell annimmt (13.3).
        if case.label == takt_conformance::generated::EDGE {
            continue;
        }
        let Some(model) = &model else { continue };
        let traced = match model.run(&p, &stimulus, &result, case.ticks) {
            Ok(t) => t,
            Err(e) => {
                out.failed.push(format!("{run}: Modell: {e}"));
                continue;
            }
        };
        let diffs = takt_prove::mismatches(&result.trace, &traced);
        if !diffs.is_empty() {
            let list: Vec<String> = diffs.iter().take(8).map(|d| format!("  {d}")).collect();
            out.failed.push(format!("{run}: Interpreter und Modell weichen ab:\n{}", list.join("\n")));
        }
        if let Ok(native) = &native {
            // Die entschiedenen Verletzungen des Modells haelt `mismatches`
            // gegen den Interpreter; gegen den erzeugten Code fallen sie auf
            // beiden Seiten weg.
            let modelled = without(&takt_conformance::run::widen_f32(&traced.render(), &f32s), takt_prove::UNMODELLED);
            let native = without(native, takt_prove::UNMODELLED);
            out.failed.extend(disagreement(&run, "Modell", &modelled, "nativ", &native));
        }
    }
    let open = unreached(name, &p, &coverage);
    let counts = open.each_ref().map(Vec::len);
    let allowed = UNREACHED
        .iter()
        .find(|(n, ..)| *n == name)
        .map_or([0; 6], |&(_, t, ps, f, proven, message, observe, ..)| [t, ps, f, proven, message, observe]);
    if counts != allowed {
        let list: Vec<String> = [
            "Uebergang",
            "besteht nie",
            "faultet nie",
            "ohne Fault (proven)",
            "ohne Fault (message)",
            "ohne Fault (observe)",
        ]
        .iter()
        .zip(&open)
        .flat_map(|(what, keys)| keys.iter().map(move |k| format!("  {what}: {k}")))
        .collect();
        out.failed.push(format!(
            "{name}: unerreicht {counts:?} (Uebergaenge, bestandene, verletzte Pruefstellen; Pruefstellen ohne Fault \
             je Grund proven, message, observe), `UNREACHED` erwartet {allowed:?}:\n{}",
            list.join("\n")
        ));
    }
    out
}

/// Was die Laeufe nicht erreichen: Uebergaenge ohne Beweis, dass sie nie
/// genommen werden; Pruefstellen, die nie bestehen; Pruefstellen ohne Fault,
/// die die Beweisdatei nicht fuehrt. `verify` urteilt ueber ein Szenario und
/// hat keinen Fault. Eine Pruefstelle, die nie faulten kann, steht statt in
/// Spalte drei in der Spalte ihres Grundes (13.2).
fn unreached(name: &str, p: &Program, coverage: &takt_interp::Coverage) -> [Vec<String>; 6] {
    use takt_interp::CoverKind;
    use takt_interp::coverage::Silent;
    let proven = takt_conformance::paths::proof(name).map(|pr| pr.tags()).unwrap_or_default();
    let unfired = takt_conformance::paths::unfired(name).map(|u| u.transitions).unwrap_or_default();
    let mut out: [Vec<String>; 6] = Default::default();
    for item in takt_interp::coverage::items(p) {
        let label = || format!("{} {}", item.machine, item.key).trim().to_string();
        match item.kind {
            CoverKind::Transition => {
                let ruled_out = unfired.iter().any(|(m, k)| *m == item.machine && *k == item.key);
                if !coverage.has(CoverKind::Transition, &item) && !ruled_out {
                    out[0].push(label());
                }
            }
            CoverKind::Check => {
                if !coverage.has(CoverKind::Check, &item) {
                    out[1].push(label());
                }
                if !item.key.starts_with("verify") && !coverage.has(CoverKind::CheckFailed, &item) {
                    out[2].push(label());
                }
            }
            CoverKind::Site => {
                if !coverage.has(CoverKind::Site, &item) {
                    out[1].push(label());
                }
                let tag = item.key.split(' ').next().and_then(takt_mir::analysis::walk::tag_of_name);
                let ruled_out = tag.is_some_and(|t| proven.contains(&(item.span.start, item.span.end, t)));
                if coverage.has(CoverKind::SiteFailed, &item) || ruled_out {
                    continue;
                }
                let column = match item.silent {
                    None => 2,
                    Some(Silent::Proven) => 3,
                    Some(Silent::Message) => 4,
                    Some(Silent::Observe) => 5,
                };
                out[column].push(label());
            }
            _ => {}
        }
    }
    out
}

/// Die Abweichungen zweier Traces nach [`compare`], fuer die Meldung mit
/// dem Anfang beider; `None`, wenn es keine gibt. Der Vergleich prueft
/// nur Ausgaenge, die beide Seiten melden; einer, den eine Seite nie
/// schreibt, ist eine Abweichung fuer sich (FB-305).
fn disagreement(run: &str, left: &str, a: &str, right: &str, b: &str) -> Option<String> {
    let names = |t: &str| common::board::output_names(t);
    let missing: Vec<String> = names(a).difference(&names(b)).cloned().collect();
    let diffs = compare(a, b);
    if missing.is_empty() && diffs.is_empty() {
        return None;
    }
    let list: Vec<String> = diffs.iter().take(8).map(|d| format!("  {d}")).collect();
    let head = |t: &str| t.lines().take(12).collect::<Vec<_>>().join("\n");
    Some(format!(
        "{run}: {left} gegen {right}: {} Abweichungen, fehlende Ausgaenge {missing:?}\n{}\n--- {left} ---\n{}\n--- {right} ---\n{}",
        diffs.len(),
        list.join("\n"),
        head(a),
        head(b)
    ))
}

/// Der Trace ohne die Zeilen der Arten `kinds` (`t=<tick> <art> …`).
fn without(trace: &str, kinds: &[(&str, &str)]) -> String {
    let dropped = |l: &str| l.split_whitespace().nth(1).is_some_and(|w| kinds.iter().any(|(k, _)| *k == w));
    trace.lines().filter(|l| !dropped(l)).map(|l| format!("{l}\n")).collect()
}

/// Die Grenzen der Abnahme stehen im Code, nicht nur im Plan.
///
/// Der Test gibt sie aus, damit ein gruener Lauf sie mitliefert — und er
/// prueft, dass die Liste nicht leer laeuft. Eine Grenze ohne Termin
/// waere eine Ausrede; jede traegt einen. Eine Mindestzahl gibt es nicht:
/// Jeder behobene Befund nimmt seine Grenze heraus (FB-382, FB-688).
#[test]
fn the_limits_of_the_acceptance_are_written_down() {
    let limits = takt_conformance::LIMITS;
    assert!(!limits.is_empty(), "die Liste ist leer");
    for l in limits {
        assert!(!l.was.is_empty() && !l.warum.is_empty(), "eine Grenze ohne Begruendung");
        assert!(!l.wann.is_empty(), "`{}` hat keinen Termin", l.was);
    }
    eprintln!("{}", takt_conformance::limits::report());
}

/// **Die Abnahme mit Eingaben** (12.5): Beide Seiten sehen denselben
/// Stimulus, und ihre Outputs stimmen ueberein.
///
/// Das ist die Haelfte, die bis Schritt 10 fehlte: Ein Lauf ohne
/// Eingaben prueft den Anfangszustand und seine Fortschreibung, nicht die
/// *Reaktion* auf Lieferungen. Ein Command ist die einfachste Form davon
/// (ein Puls, ein Byte, 8.5) — und die, die der Korpus benutzt.
#[test]
fn the_two_implementations_agree_on_recorded_inputs() {
    let Some(clang) = common::clang() else { return };
    // `16_timing` wartet auf `go` und faellt nach 200 ms zurueck; damit
    // laeuft jeder Uebergang mindestens einmal.
    let p = corpus("16_timing.takt");
    let stimulus = takt_interp::Trace::parse(
        "t=3 cmd go
t=40 cmd go
",
    )
    .expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Command { name } => Some(Stimulus::cmd(l.tick, name)),
            _ => None,
        })
        .collect();
    assert_eq!(inputs.len(), 2, "der Stimulus traegt zwei Commands");

    let native = common::run_native_all_with(&clang, &p, "eingaben", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, profile: None, order_seed: None, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();

    // Der Stimulus wirkt (KON1-015): Jedes `go` schaltet ein, und nach
    // 200 ms faellt die Lampe zurueck; ohne Stimulus bliebe sie aus. Ein
    // Rahmen, der Commands nicht setzte, liefe sonst gruen neben einem
    // Interpreter, der sie ebenso uebersaehe.
    for line in ["t=3 out led true", "t=23 out led false", "t=40 out led true"] {
        assert!(
            interpreted.contains(line),
            "`{line}` fehlt:
{interpreted}"
        );
    }
    let quiet = takt_interp::run(&p, &takt_interp::Trace::default(), &options).expect("Lauf").trace.render();
    assert!(
        !quiet.contains("out led true"),
        "ohne Stimulus schaltet nichts:
{quiet}"
    );

    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen mit Eingaben:
{}
--- Interpreter ---
{}
--- nativ ---
{}",
        diffs.len(),
        diffs.iter().take(6).map(|d| format!("  {d}")).collect::<Vec<_>>().join(
            "
"
        ),
        interpreted,
        native
    );
}

/// **Die Abnahme mit Stromelementen** (8.6, 8.7): Ein Handler laeuft
/// nativ ueber ein Fenster mit Daten.
///
/// Bis hierher war das nicht geprueft, und zwar unbemerkt: `takt_stream_count`
/// lieferte null, also lief der Handler-Dispatch des erzeugten Codes
/// zwar, aber nie ueber ein Element (FB-115). Ein leeres Fenster ist
/// gruen wie ein richtiges Ergebnis.
///
/// `23_patterns` ist der Fall, der es zeigt: ein Handler mit `matches`
/// ueber dem Produkt-DFA (8.7, 11.2). Trifft das Muster, steht `y = 7` im
/// Trace; trifft es nicht, bleibt der Anfangswert. Beide Seiten muessen
/// dasselbe sagen — und der Unterschied zwischen „trifft" und „trifft
/// nicht" ist im Trace sichtbar, sonst prueft der Test nichts.
#[test]
fn the_two_implementations_agree_on_stream_elements() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("23_patterns.takt");
    // Vier Elemente: eines trifft `"READY"`, eines gar kein Muster, und
    // zwei tragen einen Platzhalter mit verschiedenen Werten. Ohne den
    // zweiten Fall pruefte der Test nur, dass etwas ankommt; ohne die
    // letzten beiden nicht, dass die Extraktion den *Wert* trifft.
    let stimulus = takt_interp::Trace::parse(
        "t=2 in rx_log READY
t=5 in rx_log BUSY
t=8 in rx_log Erasing sector 42
t=11 in rx_log Erasing sector 7
",
    )
    .expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Input { channel, sample } => {
                Some(Stimulus::element(l.tick, channel, sample.value.as_deref().unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(inputs.len(), 4, "der Stimulus traegt vier Elemente");

    let native = common::run_native_all_with(&clang, &p, "stroeme", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, profile: None, order_seed: None, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();

    // Der Handler muss gelaufen sein: `y = 7` steht nur im Trace, wenn
    // das Muster getroffen hat. Ohne diese Zusicherung waere ein Lauf,
    // in dem beide Seiten nichts tun, ebenfalls gruen.
    assert!(
        interpreted.contains("out y 7"),
        "der Interpreter hat den Handler nicht ausgefuehrt; der Test pruefte sonst ein leeres Fenster:\n{interpreted}"
    );

    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen mit Stromelementen:\n{}\n--- Interpreter ---\n{}\n--- nativ ---\n{}",
        diffs.len(),
        diffs.iter().take(6).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n"),
        interpreted,
        native
    );
}

/// **`has` und `send` mit Daten** (8.7, 8.8): Das Muster darf an jeder
/// Stelle beginnen, und der Rumpf sendet.
///
/// Der Produkt-DFA beginnt fuer `has` an jeder Stelle einen neuen Faden
/// (8.7, 11.2); dieser Test misst, dass er dieselben Zeilen findet wie
/// der Interpreter.
#[test]
fn the_two_implementations_agree_on_has_and_send() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("24_send_has.takt");
    // Vier Zeilen: `ERR` am Anfang, in der Mitte, am Ende, und gar nicht.
    // Ein Muster, das nur am Anfang traefe, kaeme auf eine andere Zahl.
    let stimulus = takt_interp::Trace::parse(
        "t=2 in rx ERR init failed
t=4 in rx warn: ERR on bus
t=6 in rx sensor ERR
t=8 in rx all good
",
    )
    .expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Input { channel, sample } => {
                Some(Stimulus::element(l.tick, channel, sample.value.as_deref().unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(inputs.len(), 4, "der Stimulus traegt vier Zeilen");

    let native = common::run_native_all_with(&clang, &p, "has_send", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, profile: None, order_seed: None, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();

    // Drei der vier Zeilen tragen `ERR`; stuende hier eine andere Zahl,
    // haette `has` nicht an jeder Stelle gesucht.
    assert!(
        interpreted.contains("out hits 3"),
        "`has` hat nicht drei Vorkommen gefunden; der Test pruefte sonst nichts:\n{interpreted}"
    );
    // Der Treiber holt das Gesendete ab und meldet es als `out tx
    // [bytes]` (8.8) — `compare` prueft die Zeile also gegen den
    // Interpreter. Die Zusicherung hier belegt, dass ueberhaupt gesendet
    // wurde: Ein Lauf ohne `send` waere sonst ebenfalls gruen.
    assert!(
        native.contains("out tx [0x61, 0x63, 0x6b, 0x20, 0x31, 0x0a]"),
        "`ack 1` fehlt im nativen Trace:\n{native}"
    );

    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen bei `has`/`send`:\n{}\n--- Interpreter ---\n{}\n--- nativ ---\n{}",
        diffs.len(),
        diffs.iter().take(6).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n"),
        interpreted,
        native
    );
}

/// **Dispatch ueber den Produkt-DFA** (8.7, 11.2, FB-282): Ein Durchlauf
/// je Element entscheidet, welche der vier Textmuster treffen; der Guard,
/// der Wertebereich und die Reihenfolge entscheiden, welcher Handler
/// laeuft. Jede Zeile des Stimulus trifft einen anderen Fall.
#[test]
fn the_product_automaton_dispatches_like_the_interpreter() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("100_dispatch.takt");
    // 1: Guard haelt. 5: Guard faellt. 5: zwanzig Ziffern sind kein `int`.
    // 5: neunzehn Ziffern ueber `i64::MAX` — der Automat trifft, die
    // Extraktion nicht. 2: `has` an der fruehesten Stelle, und an einer
    // spaeteren, wenn die erste nicht traegt. 3: `has` vor `matches`.
    // 5: `{_}` endet am ersten `:`. 4: `{_}:{k:word}` trifft. 5: `has` mit
    // Ueberlauf an jeder Stelle.
    let stimulus = takt_interp::Trace::parse(
        "t=2 in rx code 42
t=4 in rx code 700
t=6 in rx code 99999999999999999999
t=8 in rx code 9999999999999999999
t=10 in rx x ERR 12 ERR 7
t=12 in rx ERR x ERR 5
t=14 in rx WARN: disk
t=16 in rx a:b:c
t=18 in rx id:abc
t=20 in rx ERR 9999999999999999999
",
    )
    .expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Input { channel, sample } => {
                Some(Stimulus::element(l.tick, channel, sample.value.as_deref().unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(inputs.len(), 10, "der Stimulus traegt zehn Zeilen");

    let native = common::run_native_all_with(&clang, &p, "dispatch", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, profile: None, order_seed: None, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();

    // Jeder Handler lief mindestens einmal; sonst pruefte der Vergleich
    // einen Fall weniger, als der Stimulus verspricht.
    for which in 1..=5 {
        assert!(interpreted.contains(&format!("out which {which}")), "Handler {which} lief nie:\n{interpreted}");
    }
    assert!(interpreted.contains("out value 5"), "`has` fand die spaetere Stelle nicht:\n{interpreted}");

    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen im Dispatch:\n{}\n--- Interpreter ---\n{}\n--- nativ ---\n{}",
        diffs.len(),
        diffs.iter().take(8).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n"),
        interpreted,
        native
    );
}

/// Die Formatangaben aus 3.9 im erzeugten Code: `{x}`, `{x:hex}`,
/// `{x:04}` (KON1-030).
///
/// Sie laufen ueber dieselbe Ziffernrechnung, unterscheiden sich aber in
/// Basis, Vorzeichen und Fuellung — und jede davon hat einen Rand: die
/// Null, das Minus vor der Zahl und vor der Fuellung, `i64::MIN` (dessen
/// Betrag kein `i64` ist), `i64::MAX` und die Fuellung, die kuerzer ist als
/// die Zahl. `hex` zaehlt das Bitmuster (3.9). Der Text je Tick steht hier,
/// sonst bestuende ein Lauf, in dem beide Seiten dasselbe Falsche schreiben;
/// `compare` haelt ihn zudem gegen den Interpreter.
#[test]
fn the_format_specs_produce_the_expected_text() {
    let Some(clang) = common::clang() else { return };
    let src = "system:\n    language = 1\n    tick     = 10 ms\n\n\
               output tx : stream<u8> @ hw(\"u/tx\") with max_rate = 100000 Hz, capacity = 256\n\n\
               machine m:\n    var k : int = 0\n    var i : int in 0..5 = 0\n    initial RUN\n\n\
               \x20   state RUN:\n        loop:\n\
               \x20           k = [0, -1, -9223372036854775807 - 1, 123456, -5, 9223372036854775807][i]\n\
               \x20           send tx, \"d={k} h={k:hex} p={k:04};\"\n\
               \x20           i = (i + 1) % 6\n";
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(src, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let native = common::run_native_all(&clang, &p, "format", 6).unwrap_or_else(|e| panic!("{e}"));
    let interpreted = interpret(&p, 6).trace.render();
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
    // Der Treiber meldet die Bytes als `out tx [..]` (8.8).
    let text = |tick: u64| -> String {
        let head = format!("t={tick} out tx [");
        let line = native.lines().find(|l| l.starts_with(&head)).unwrap_or_else(|| panic!("t={tick}:\n{native}"));
        let bytes = line[head.len()..].trim_end_matches(']').split(", ");
        bytes.filter_map(|b| u8::from_str_radix(b.trim_start_matches("0x"), 16).ok()).map(char::from).collect()
    };
    for (tick, want) in [
        (0, "d=0 h=0 p=0000;"),
        (1, "d=-1 h=ffffffffffffffff p=-001;"),
        (2, "d=-9223372036854775808 h=8000000000000000 p=-9223372036854775808;"),
        (3, "d=123456 h=1e240 p=123456;"),
        (4, "d=-5 h=fffffffffffffffb p=-005;"),
        (5, "d=9223372036854775807 h=7fffffffffffffff p=9223372036854775807;"),
    ] {
        assert_eq!(text(tick), want, "t={tick}");
    }
}

/// Tunables (8.4): Der Parametervektor aendert sich an der Tick-Grenze —
/// beide Seiten lesen denselben Wert im selben Tick, und ein Wert
/// ausserhalb der Range bleibt auf beiden Seiten ohne Wirkung.
#[test]
fn a_tunable_changes_the_parameter_vector_at_its_tick() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("41_tunables.takt");
    let stimulus = takt_interp::Trace::parse(
        "t=3 tune GAIN 5
t=6 tune GAIN 200
t=8 tune GAIN 7
",
    )
    .expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Tune { name, value, .. } => {
                Some(Stimulus::Tune { tick: l.tick, name: name.clone(), text: value.clone() })
            }
            _ => None,
        })
        .collect();
    let options = takt_interp::RunOptions { ticks: TICKS, profile: None, order_seed: None, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();
    // Der Stimulus wirkt (KON1-015): `y = k * GAIN` mit `k` gleich Tick + 1
    // springt an jeder angenommenen Grenze auf den neuen Faktor, der Wert
    // 200 ausserhalb der Range bleibt ohne Wirkung. Ohne Stimulus rechnet
    // der Lauf durchgehend mit 2.
    for line in ["t=2 out y 6", "t=3 out y 20", "t=6 out y 35", "t=8 out y 63"] {
        assert!(
            interpreted.contains(&format!(
                "{line}
"
            )),
            "`{line}` fehlt:
{interpreted}"
        );
    }
    let quiet = takt_interp::run(&p, &takt_interp::Trace::default(), &options).expect("Lauf").trace.render();
    assert!(
        quiet.contains(
            "t=8 out y 18
"
        ),
        "ohne Stimulus bleibt GAIN 2:
{quiet}"
    );
    let native = common::run_native_all_with(&clang, &p, "41_tunables.takt", TICKS, &inputs)
        .unwrap_or_else(|e| panic!("41_tunables.takt: {e}"));
    let diffs = compare(&interpreted, &native);
    let list: Vec<String> = diffs.iter().map(|d| format!("  {d}")).collect();
    assert!(
        diffs.is_empty(),
        "{} Abweichungen:
{}",
        diffs.len(),
        list.join(
            "
"
        )
    );
}

/// Record-Elemente auf Stroemen (8.6, 8.7, plan/m6.md 2.14) und `peek`
/// (FB-15) nativ: Der Rahmen liefert `Pulse(...)` als kanonische
/// Byteform, Handler und Guard vergleichen die Felder, die Bindung
/// traegt `t`, `seq` und `data`/`text` — und ein `peek` laesst den
/// Handler desselben Ticks das Element noch sehen.
#[test]
fn the_two_implementations_agree_on_record_elements_and_peek() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("49_record_streams.takt");
    let stimulus = takt_interp::Trace::parse(
        "t=2 in edges Pulse(true, 3)
t=4 in edges Pulse(false, 5)
t=6 in edges Pulse(true, 9)
t=8 in edges Pulse(false, 7)
t=10 in rx go 42
t=12 in rx stop
t=14 in edges Pulse(true, 1)
",
    )
    .expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Input { channel, sample } => {
                Some(Stimulus::element(l.tick, channel, sample.value.as_deref().unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(inputs.len(), 7, "der Stimulus traegt sieben Elemente");

    let native = common::run_native_all_with(&clang, &p, "records", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, profile: None, order_seed: None, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();

    // Jede Zusicherung belegt ein Konstrukt: das Record-Muster im Handler
    // (`rises`, `pin` aus `data`), der Guard mit zwei Feldern (`armed`),
    // `peek` (`peeked`), und `seq`/`t`/`text` der Textbindung.
    for line in ["out rises 3", "out pin 9", "out armed true", "out peeked true", "out late true", "out width 5"] {
        assert!(interpreted.contains(line), "`{line}` fehlt im Interpreter-Trace:\n{interpreted}");
    }

    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen mit Record-Elementen:\n{}\n--- Interpreter ---\n{}\n--- nativ ---\n{}",
        diffs.len(),
        diffs.iter().take(6).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n"),
        interpreted,
        native
    );
}

/// **Trigger auf beiden Seiten** (7.5, Satz 9.4.4).
///
/// Der Hauptlauf treibt keine Stroeme, ein Trigger feuerte dort also
/// nie — und ein Lauf, in dem beide Seiten nichts tun, waere gruen. Der
/// Test schickt darum ein passendes Element und prueft, dass die
/// geplante Ausgabe auf beiden Seiten zur selben Zeit steht.
#[test]
fn the_two_implementations_agree_on_triggers() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("65_trigger.takt");
    let stimulus = takt_interp::Trace::parse("t=2 in dut_log Erasing sector 7\n").expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Input { channel, sample } => {
                Some(Stimulus::element(l.tick, channel, sample.value.as_deref().unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(inputs.len(), 1);

    let native =
        common::run_native_all_with(&clang, &p, "65_trigger", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();

    // Ohne diese Zusicherung pruefte der Test einen Trigger, der nie feuert.
    assert!(interpreted.contains("out vbus false"), "der Trigger hat nicht gefeuert:\n{interpreted}");

    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen mit Trigger:\n{}\n--- Interpreter ---\n{}\n--- nativ ---\n{}",
        diffs.len(),
        diffs.iter().take(6).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n"),
        interpreted,
        native
    );
}

/// **Die drei Regeln der Trigger-Phase** (7.5, FB-484), je ein Fall:
/// `soon 1` kommt, bevor `soon` armiert ist, und loest danach nichts aus;
/// `soon 2` mit `.t` mitten im Tick plant `event.t + 2 ms`, das vor dem
/// Tick liegt und doch nicht nach der Reaktion `event.t + bound`; `early 0`
/// plant vor der Reaktion, und der `TimingFault` geht als vorgemerkter
/// Fault an `ctrl`, ohne den Lauf zu beenden.
const TRIGGER_RULES: &str = "system:
    language = 1
    tick     = 10 ms

input  dut : stream<line<32>> @ hw(\"u/rx\") with capacity = 8, max_rate = 400 Hz

output a     : bool        @ hw(\"o/a\")     with safe = true
output b     : bool        @ hw(\"o/b\")     with safe = true
output phase : int in 0..9 @ hw(\"o/phase\") with safe = 0

trigger soon:
    when dut matches \"soon {n:int}\"
    then at event.t + 2 ms: a = false
    bound 1 ms

trigger early:
    when dut matches \"early {n:int}\"
    then at event.t + event.n * 1 us: b = false
    bound 1 ms

machine ctrl:
    fault -> HANDLED
    initial WAIT

    state WAIT:
        enter:
            phase = 1
        after 50 ms: -> ARMED

    state ARMED:
        enter:
            phase = 2
            arm soon
            arm early
        when soon.fired as f: -> FIRED

    state FIRED:
        enter:
            phase = 3

    state HANDLED:
        enter:
            phase = 9

machine late_reader:
    initial IDLE

    state IDLE:
        after 200 ms: -> READ

    state READ:
        on dut as l:
            pass
";

#[test]
fn the_trigger_rules_agree() {
    let Some(clang) = common::clang() else { return };
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(TRIGGER_RULES, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let stimulus = takt_interp::Trace::parse("t=1 in dut soon 1\nt=7 in dut soon 2 t=65000000\nt=8 in dut early 0\n")
        .expect("Stimulus");
    let options = takt_interp::RunOptions { ticks: TICKS, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();
    for want in ["t=7 out a false", "fault ctrl Timing", "out phase 9"] {
        assert!(interpreted.contains(want), "`{want}` fehlt im Interpreter:\n{interpreted}");
    }
    assert!(!interpreted.contains("out b false"), "die verspaetete Ausgabe ist geplant:\n{interpreted}");
    let inputs = Stimulus::from_trace(&stimulus).expect("Stimulus");
    let native =
        common::run_native_all_with(&clang, &p, "trigger_rules", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **`m.state` in einer Sequenz ist der Zustand der Sequenz** (FB-469):
/// Waehrend `ctrl` die Segmente von `RUN` abarbeitet (`RUN.S0`, `RUN.S1`),
/// gilt `ctrl.state == RUN` — nicht die erste Variante und nicht der
/// eigene Zustand `S0`, der wie ein Segment heisst.
const SEQUENCE_STATE: &str = "system:
    language = 1
    tick     = 10 ms

output in_run : bool @ hw(\"o/in_run\") with safe = false
output in_s0  : bool @ hw(\"o/in_s0\")  with safe = false

machine ctrl:
    initial IDLE

    state IDLE:
        after 20 ms: -> RUN

    state RUN:
        sequence:
            wait 30 ms
            wait 30 ms
            -> S0

    state S0:
        after 20 ms: -> IDLE

machine watch:
    initial W

    state W:
        loop:
            in_run = ctrl.state == RUN
            in_s0 = ctrl.state == S0
";

#[test]
fn a_sequence_reports_its_state() {
    let Some(clang) = common::clang() else { return };
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(SEQUENCE_STATE, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let interpreted = run_interpreted(&p);
    let first = |want: &str| interpreted.lines().position(|l| l.ends_with(want));
    let (run, s0) = (first("out in_run true"), first("out in_s0 true"));
    assert!(run.is_some() && run < s0, "die Sequenz meldet nicht `RUN`:\n{interpreted}");
    let native = common::run_native_all(&clang, &p, "sequence_state", TICKS).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **Ein Feld ausserhalb seiner Range ist `malformed`** (8.6, FB-470): in
/// der Textform `Frame(50)` und in der Byteform des Werts 60 verwirft der
/// Rand das Element auf beiden Seiten; `Frame(5)` kommt an.
const RANGED_FRAME: &str = "system:
    language = 1
    tick     = 10 ms

record Frame:
    id : int in 0..9

input  rx   : stream<Frame> @ hw(\"u/rx\") with max_rate = 100 Hz
output seen : int in 0..9 @ hw(\"o/seen\") with safe = 0

machine m:
    initial RUN

    state RUN:
        on rx as f:
            seen = f.data.id
";

#[test]
fn a_field_outside_its_range_is_malformed() {
    let Some(clang) = common::clang() else { return };
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(RANGED_FRAME, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let stimulus = takt_interp::Trace::parse("t=1 in rx Frame(5)\nt=2 in rx Frame(50)\nt=3 in rx 0x3c00000000000000\n")
        .expect("Stimulus");
    let options = takt_interp::RunOptions { ticks: TICKS, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();
    for want in ["t=1 out seen 5", "malformed=1", "malformed=2"] {
        assert!(interpreted.contains(want), "`{want}` fehlt im Interpreter:\n{interpreted}");
    }
    let inputs = Stimulus::from_trace(&stimulus).expect("Stimulus");
    let native =
        common::run_native_all_with(&clang, &p, "ranged_frame", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// Dasselbe aus einem `sim`-Bytestrom (8.3): Die Bytes `60, 0, …` sind die
/// kanonische Form von `Frame(60)` und kommen als `malformed` an.
const FED_FRAME: &str = "system:
    language = 1
    tick     = 10 ms

record Frame:
    id : int in 0..9

input  rx     : stream<Frame> @ hw(\"u/rx\") with max_rate = 100 Hz
output rx_sim : stream<u8>    @ sim(\"u/rx\") with capacity = 64
output seen   : int in 0..9   @ hw(\"o/seen\") with safe = 0

machine plant:
    var k : int in 0..99 = 0
    initial P

    state P:
        loop:
            k = (k + 1) % 100
            if k == 2 or k == 4:
                for i in range(8):
                    send rx_sim, (5 if k == 2 else 60) as u8 if i == 0 else 0

machine m:
    initial RUN

    state RUN:
        on rx as f:
            seen = f.data.id
";

#[test]
fn a_fed_field_outside_its_range_is_malformed() {
    let Some(clang) = common::clang() else { return };
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(FED_FRAME, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let interpreted = run_interpreted(&p);
    for want in ["out seen 5", "malformed=1"] {
        assert!(interpreted.contains(want), "`{want}` fehlt im Interpreter:\n{interpreted}");
    }
    let native = common::run_native_all(&clang, &p, "fed_frame", TICKS).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **Ein `sim`-gespeister Strom fuellt sich wie eine Lieferung** (8.3, 8.6,
/// FB-488): Die Elemente kommen zu Beginn des naechsten Ticks an, nach der
/// Eviction des vorigen — vier je Tick passen in `capacity = 4`, obwohl der
/// Leser die vorigen vier erst am Tick-Ende freigibt —, und sechs
/// verdraengen mit `drop_oldest` die zwei aeltesten.
const FED_BYTES: &str = "system:
    language = 1
    tick     = 10 ms

input  rx     : stream<u8> @ hw(\"u/rx\") with max_rate = 400 Hz, capacity = 4, overflow = drop_oldest
output rx_sim : stream<u8> @ sim(\"u/rx\") with capacity = 64
output last   : int in 0..255 @ hw(\"o/last\") with safe = 0

machine plant:
    var k : int in 0..99 = 0
    initial P

    state P:
        loop:
            k = (k + 1) % 100
            for i in range(6):
                if i < 4 or k == 3:
                    send rx_sim, i as u8

machine m:
    initial RUN

    state RUN:
        on rx as b:
            last = b.data as int
";

#[test]
fn a_fed_stream_fills_like_a_delivery() {
    let Some(clang) = common::clang() else { return };
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(FED_BYTES, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let interpreted = run_interpreted(&p);
    for want in ["out last 5", "dropped=2 overflowed=0"] {
        assert!(interpreted.contains(want), "`{want}` fehlt im Interpreter:\n{interpreted}");
    }
    let native = common::run_native_all(&clang, &p, "fed_bytes", TICKS).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **Eine Dauer in einem Record schreibt der Rahmen wie der Interpreter**
/// (T2): in ihrer groessten ganzzahligen Einheit, als Feld von
/// `Name(f1, f2)`. Den MCU-Rahmen betrifft das noch nicht, er schreibt
/// keine Record-Ausgaenge (FB-312).
#[test]
fn a_duration_in_a_record_is_written_alike() {
    let Some(clang) = common::clang() else { return };
    let src = "\
system:
    language = 1
    tick     = 10 ms

record Timing:
    period : Duration
    count  : int

output timing : Timing @ sim(\"o/timing\")

machine m:
    var k : int in 0..2 = 0

    initial RUN

    state RUN:
        loop:
            if k == 0:
                timing = Timing(period = 90 min, count = k)
            else:
                timing = Timing(period = 250 us, count = k)
            k = (k + 1) % 2
";
    let options = takt_sema::Options {
        policy: takt_diag::Policy::default(),
        build: takt_sema::Build::Sim,
        profile: None,
        ..Default::default()
    };
    let p = takt_sema::compile(src, &options).program.expect("Programm");
    let native = common::run_native_all(&clang, &p, "record_duration", 4).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: 4, ..Default::default() };
    let interpreted = takt_interp::run(&p, &takt_interp::Trace::default(), &options).expect("Lauf").trace.render();
    // Der Rahmen schreibt nach jeder Zahl ein Leerzeichen (FB-690).
    let written = native.replace(" )", ")");
    assert!(written.contains("out timing Timing(90 min, 0)"), "{native}");
    assert!(written.contains("out timing Timing(250 us, 1)"), "{native}");
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **`o.jitter` ist in beiden Implementierungen null** (7.5): Der Wert
/// gehoert der Bindung, und ohne Hardware-Konfiguration schreiben beide
/// Seiten exakt; der Codegen fragt die Runtime (`takt_jitter`).
#[test]
fn the_jitter_of_an_output_is_zero_without_a_configuration() {
    let Some(clang) = common::clang() else { return };
    let src = "system:
    language = 1
    tick     = 1 ms

output strobe : bool     @ hw(\"gpio/strobe\") with safe = false
output spread : Duration @ hw(\"o/spread\") with safe = 0 s

machine m:
    initial RUN

    state RUN:
        loop:
            spread = strobe.jitter
            strobe = strobe.jitter < 5 us
";
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let p = takt_sema::compile(src, &options).program.expect("Programm");
    let native = common::run_native_all(&clang, &p, "jitter", 3).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: 3, ..Default::default() };
    let interpreted = takt_interp::run(&p, &takt_interp::Trace::default(), &options).expect("Lauf").trace.render();
    assert!(interpreted.contains("t=0 out strobe true"), "{interpreted}");
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **Der QP-Loeser trifft die bekannte Loesung** (11.4, Satz 9.4.4).
///
/// `H = diag(2, 4)`, `g = (-2, -8)`: unbeschraenkt liegt das Minimum bei
/// `(1, 2)`. Mit `ub = (0.5, 1.5)` liegen beide Komponenten am Rand, und
/// die Projektion trifft ihn genau — nicht ungefaehr.
#[test]
fn qp_box_solves_a_two_by_two_problem() {
    let p = corpus("69_qp_box.takt");
    let options = takt_interp::RunOptions { ticks: 2, ..Default::default() };
    let trace = takt_interp::run(&p, &takt_interp::Trace::default(), &options).expect("Lauf").trace.render();

    for (channel, want) in [("x_tight", "0.5"), ("y_tight", "1.5"), ("both_ok", "true")] {
        let line = format!("out {channel} {want}");
        assert!(
            trace.contains(&line),
            "`{line}` fehlt:
{trace}"
        );
    }
    // Der unbeschraenkte Fall konvergiert gegen (1, 2); nach 200
    // Iterationen steht `y` exakt, `x` bis auf die Schrittweite.
    assert!(trace.contains("out y_free 2"), "{trace}");
    let x = trace
        .lines()
        .find_map(|l| l.strip_prefix("t=0 out x_free ").map(|v| v.parse::<f64>().expect("Zahl")))
        .expect("x_free");
    assert!((x - 1.0).abs() < 1e-6, "x_free = {x}");
}

/// **Capture-Fenster auf beiden Seiten** (8.9, Satz 9.4.4).
#[test]
fn the_two_implementations_agree_on_capture_windows() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("66_capture.takt");
    let stimulus =
        takt_interp::Trace::parse("t=2 in wave 20000000;2;2;1000.0;[1.0, 2.0, 0.5, 3.0]\n").expect("Stimulus");
    let inputs: Vec<Stimulus> = stimulus
        .lines
        .iter()
        .filter_map(|l| match &l.kind {
            takt_interp::trace::LineKind::Input { channel, sample } => {
                Some(Stimulus::element(l.tick, channel, sample.value.as_deref().unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(inputs.len(), 1);

    let native =
        common::run_native_all_with(&clang, &p, "66_capture", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();

    // Ohne diese Zusicherung pruefte der Test ein leeres Fenster.
    assert!(interpreted.contains("out dip 0.5 V"), "der Handler lief nicht:\n{interpreted}");

    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen mit Capture:\n{}\n--- Interpreter ---\n{}\n--- nativ ---\n{}",
        diffs.len(),
        diffs.iter().take(6).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n"),
        interpreted,
        native
    );
}

/// **Faults von aussen kommen auf beiden Wegen gleich an** (5.3, 5.4,
/// FB-332): ein Operator-Abort, ein Ueberlauf fuer alle Maschinen und ein
/// Treiberfehler fuer den Besitzer eines Outputs, als Stimulus — die
/// Zeilen, mit denen eine Aufzeichnung sie nachspielt (12.5). Korpus 90 hat
/// eine inaktive Maschine (`slow`), eine mit Latch und eine ohne Fault-Ziel;
/// ein Runtime-Fault ist nicht idempotent und eskaliert.
#[test]
fn faults_from_outside_arrive_alike() {
    let Some(clang) = common::clang() else { return };
    let p = corpus("90_abort.takt");
    let stimulus = takt_interp::Trace::parse(
        "t=12 abort
t=20 runtime Overrun
t=25 runtime Driver b_out
t=26 runtime Driver b_out
t=31 runtime Hardware
",
    )
    .expect("Stimulus");
    let inputs = Stimulus::from_trace(&stimulus).expect("Stimulus");
    assert_eq!(inputs.len(), 5, "Abort und vier Runtime-Faults");
    let native =
        common::run_native_all_with(&clang, &p, "von_aussen", TICKS, &inputs).unwrap_or_else(|e| panic!("{e}"));
    let options = takt_interp::RunOptions { ticks: TICKS, profile: None, order_seed: None, ..Default::default() };
    let interpreted = takt_interp::run(&p, &stimulus, &options).expect("Lauf").trace.render();
    for kind in ["Abort", "Runtime(Overrun)", "Runtime(Driver)", "Runtime(Hardware)"] {
        assert!(interpreted.contains(kind), "`{kind}` fehlt im Interpreter:\n{interpreted}");
    }
    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen:\n{}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}",
        diffs.len(),
        diffs.iter().take(8).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n")
    );
}

/// Zwei Maschinen ohne Abort: `b` steht in `RUN` mit `b_out = 2`; ein
/// Fault fuehrt nach `SAFE` mit `b_out = 9`.
const MACHINE_B: &str = "machine b:
    fault -> SAFE
    initial RUN

    state RUN:
        enter:
            b_out = 2

    state SAFE:
        enter:
            b_out = 9
";

/// Die Programme zu FB-751: `abort` im Eintritt des Anfangszustands, dasselbe
/// neben zwei Instanzen einer Vorlage, und ein `abort` im Eintritt eines
/// Fault-Ziels, das erst ein Fault-Uebergang im Tick 0 erreicht.
fn tick_zero_aborts() -> [(&'static str, String); 3] {
    let head = "system:\n    language = 1\n    tick     = 10 ms\n\n";
    let a_start = "machine a:\n    fault -> SAFE\n    initial START\n\n    state START:\n        enter:\n            \
                   a_out = 1\n        loop:\n            abort \"Halt im Start\"\n\n    state SAFE:\n        enter:\n            \
                   a_out = 8\n";
    let plain = format!(
        "{head}output a_out : int in 0..9 @ hw(\"o/a\") with safe = 0\n\
         output b_out : int in 0..9 @ hw(\"o/b\") with safe = 0\n\n{a_start}\n{MACHINE_B}"
    );
    let instances = format!(
        "{head}output a_out : int in 0..9 @ hw(\"o/a\") with safe = 0\n\
         output o1    : int in 0..9 @ hw(\"o/1\") with safe = 0\n\
         output o2    : int in 0..9 @ hw(\"o/2\") with safe = 0\n\n{a_start}\n\
         machine valve(o: output int in 0..9):\n    fault -> SAFE\n    initial RUN\n\n    state RUN:\n        enter:\n            \
         o = 2\n\n    state SAFE:\n        enter:\n            o = 9\n\n\
         instance v1 = valve(o = o1)\ninstance v2 = valve(o = o2)\n"
    );
    let reached = format!(
        "{head}input  p     : int in 0..9 @ hw(\"i/p\")\n\
         output a_out : int in 0..9 @ hw(\"o/a\") with safe = 0\n\
         output b_out : int in 0..9 @ hw(\"o/b\") with safe = 0\n\n\
         machine a:\n    fault -> ALARM\n    initial START\n\n    state START:\n        loop:\n            \
         check p.or(0) > 5, \"zu klein\"\n\n    state ALARM:\n        enter:\n            a_out = 7\n        loop:\n            \
         abort \"Alarm\"\n\n{MACHINE_B}"
    );
    [("eintritt", plain), ("instanzen", instances), ("fault-ziel", reached)]
}

/// **Ein `abort` im Tick 0 erreicht jede andere Maschine im Tick 0** (5.4:
/// in der Abort-Phase desselben Ticks, auch nach den Eintritten; FB-751):
/// im Eintritt des Anfangszustands, neben zwei Instanzen einer Vorlage und im
/// Eintritt eines Fault-Ziels, das ein Fault-Uebergang im Tick 0 erreicht.
/// Interpreter und Modell stellten ihn nie zu, der erzeugte Code erst im
/// Tick 1 nach dessen planmaessigen Schritten.
#[test]
fn an_abort_in_tick_zero_reaches_every_machine_in_tick_zero() {
    let Some(clang) = common::clang() else { return };
    for (label, src) in tick_zero_aborts() {
        let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
        let out = takt_sema::compile(&src, &options);
        let p = out.program.unwrap_or_else(|| panic!("{label}: {:?}", out.diagnostics));
        let stimulus = takt_interp::Trace::default();
        let options = takt_interp::RunOptions { ticks: 3, inputs: true, ..Default::default() };
        let result = takt_interp::run(&p, &stimulus, &options).unwrap_or_else(|e| panic!("{label}: {e:?}"));
        let interpreted = result.trace.render();
        let others: &[&str] = if label == "instanzen" { &["v1", "v2"] } else { &["b"] };
        for m in others {
            let line = format!("t=0 fault {m} Abort");
            assert!(interpreted.contains(&line), "{label}: `{line}` fehlt:\n{interpreted}");
        }
        assert!(!interpreted.contains("t=1 fault"), "{label}: ein zweiter Abort im Tick 1:\n{interpreted}");
        let native = common::run_native_all(&clang, &p, &format!("abort_tick0_{label}"), 3)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        if let Some(e) = disagreement(label, "Interpreter", &interpreted, "nativ", &native) {
            panic!("{e}");
        }
        let model = takt_prove::encode(&p).unwrap_or_else(|e| panic!("{label}: {}", e.what));
        let traced = model.run(&p, &stimulus, &result, 3).unwrap_or_else(|e| panic!("{label}: Modell: {e}"));
        let diffs = takt_prove::mismatches(&result.trace, &traced);
        assert!(diffs.is_empty(), "{label}: Interpreter und Modell: {diffs:?}\n{interpreted}\n{}", traced.render());
    }
}

/// Ein Byteblock als Takt-Funktion aus einer Hexfolge.
fn bytes_fn(name: &str, cap: usize, hex: &str) -> String {
    let items: Vec<String> =
        hex.as_bytes().chunks(2).map(|p| format!("0x{}", std::str::from_utf8(p).expect("ascii"))).collect();
    format!(
        "fn {name}() -> bytes<{cap}>:\n    var b : bytes<{cap}> = default\n    for x in [{}]:\n        b.push(x as u8)\n    return b\n\n",
        items.join(", ")
    )
}

/// Die Eingaben der ersten Zeile einer Funktion aus den Krypto-Bloecken.
fn crypto_line(fun: &str, nth: usize) -> Vec<String> {
    let spec = include_str!("../../../grammar/takt-native.md");
    let line = spec.lines().filter_map(|l| l.trim().strip_prefix(fun)?.split_once(':')).nth(nth).expect("Zeile");
    line.0.split_whitespace().map(str::to_string).collect()
}

/// **Die Natives aus M10 Schritt 21 im erzeugten Code** (4.5, Satz
/// 9.4.4): `fft256` als Funktion ueber `[256] float` (Feld als kanonischer
/// Puffer), `rsa3072_verify` als Job, `aes_gcm_decrypt` mit passendem und
/// mit gekipptem Tag (`Err(FAILED)`). Interpreter und Produktrahmen rufen
/// dieselbe Implementierung (FB-293); verglichen wird, was dazwischen liegt.
#[test]
fn the_new_natives_agree_with_the_interpreter() {
    let Some(clang) = common::clang() else { return };
    let (rsa, good, bad) =
        (crypto_line("rsa3072_verify", 0), crypto_line("aes_gcm_decrypt", 1), crypto_line("aes_gcm_decrypt", 4));
    let src = format!(
        "system:\n    language = 1\n    tick = 1 ms\n
native fn fft256(x: [256] float) -> [256] float with cost = 8400, stack = 9000, total
native job rsa3072_verify(key: bytes<384>, digest: bytes<32>, sig: bytes<384>) -> bool with cost = 900, stack = 10464, duration = 5 ms, total
native job aes_gcm_decrypt(key: bytes<32>, nonce: bytes<12>, aad: bytes<16>, data: bytes<64>, tag: bytes<16>) -> bytes<64> with cost = 300, stack = 2752, duration = 3 ms, total

output spectrum : float      @ sim(\"o/spectrum\")
output verified : bool       @ sim(\"o/verified\")
output plain    : int in 0..64 @ sim(\"o/plain\")
output first    : u8         @ sim(\"o/first\")
output failed   : bool       @ sim(\"o/failed\")

{}{}{}{}{}{}{}{}{}
machine m:
    var x : [256] float = default
    var y : [256] float = default
    initial RUN
    state RUN:
        loop:
            for i in range(256):
                x[i] = ((i * 37) % 101) as float / 50.0 - 1.0
            y = fft256(x)
            spectrum = y[2] + y[7] * 0.5 - y[255]
        sequence:
            job r = rsa3072_verify(key = key(), digest = digest(), sig = sig())
            until r.done timeout 1 s -> STUCK
            verified = r.result.or(false)
            job a = aes_gcm_decrypt(key = k(), nonce = nonce(), aad = aad(), data = data(), tag = good_tag())
            until a.done timeout 1 s -> STUCK
            plain = a.result.or(default).len
            first = a.result.or(default)[0]
            job a = aes_gcm_decrypt(key = k(), nonce = nonce(), aad = aad(), data = data(), tag = bad_tag())
            until a.done timeout 1 s -> STUCK
            failed = a.result.err.or(PENDING) == FAILED
            -> DONE
    state DONE:
        when false: -> RUN
    state STUCK:
        when false: -> RUN
",
        bytes_fn("key", 384, &rsa[0]),
        bytes_fn("digest", 32, &rsa[1]),
        bytes_fn("sig", 384, &rsa[2]),
        bytes_fn("k", 32, &good[0]),
        bytes_fn("nonce", 12, &good[1]),
        bytes_fn("aad", 16, &good[2]),
        bytes_fn("data", 64, &good[3]),
        bytes_fn("good_tag", 16, &good[4]),
        bytes_fn("bad_tag", 16, &bad[4]),
    );
    let options = takt_sema::Options {
        policy: takt_diag::Policy::default(),
        build: takt_sema::Build::Sim,
        profile: None,
        ..Default::default()
    };
    let out = takt_sema::compile(&src, &options);
    let errors: Vec<String> = out.diagnostics.iter().filter(|d| d.is_error()).map(|d| format!("{d}")).collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let p = out.program.expect("Programm");
    let interpreted = run_interpreted(&p);
    for want in ["out verified true", "out plain 57", "out failed true"] {
        assert!(interpreted.contains(want), "`{want}` fehlt im Interpreter:\n{interpreted}");
    }
    let native = common::run_native_all(&clang, &p, "natives_21", TICKS).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(
        diffs.is_empty(),
        "{} Abweichungen:\n{}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}",
        diffs.len(),
        diffs.iter().take(8).map(|d| format!("  {d}")).collect::<Vec<_>>().join("\n")
    );
}

/// **Eine Signaturpruefung mit Argumenten falscher Laenge ist `false`**
/// (4.5, FB-487): Der Schluessel aus `default` ist leer. Vorher endete der
/// Interpreter mit einem Bug und der erzeugte Code mit `Err(FAILED)`.
#[test]
fn a_signature_check_with_a_short_key_is_false() {
    let Some(clang) = common::clang() else { return };
    let src = "system:\n    language = 1\n    tick = 1 ms\n\n\
               native job ecdsa_p256_verify(key: bytes<64>, digest: bytes<32>, sig: bytes<64>) -> bool \
               with cost = 300, stack = 5600, duration = 3 ms, total\n\n\
               output verified : bool @ sim(\"o/verified\")\n\
               output failed   : bool @ sim(\"o/failed\")\n\n\
               machine m:\n    var key    : bytes<64> = default\n    var digest : bytes<32> = default\n\
               \x20   var sig    : bytes<64> = default\n    initial RUN\n\n    state RUN:\n        sequence:\n\
               \x20           job e = ecdsa_p256_verify(key = key, digest = digest, sig = sig)\n\
               \x20           until e.done timeout 1 s -> STUCK\n\
               \x20           verified = e.result.or(true)\n\
               \x20           failed = e.result.err.or(PENDING) == FAILED\n\
               \x20           -> DONE\n\
               \x20   state DONE:\n        when false: -> RUN\n\
               \x20   state STUCK:\n        when false: -> RUN\n";
    let options = takt_sema::Options { build: takt_sema::Build::Sim, ..Default::default() };
    let out = takt_sema::compile(src, &options);
    let p = out.program.unwrap_or_else(|| panic!("{:?}", out.diagnostics));
    let interpreted = run_interpreted(&p);
    for want in ["out verified false", "out failed false"] {
        assert!(interpreted.contains(want), "`{want}` fehlt im Interpreter:\n{interpreted}");
    }
    let native = common::run_native_all(&clang, &p, "short_key", TICKS).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- Interpreter ---\n{interpreted}\n--- nativ ---\n{native}");
}

/// **Ueber 64 Text-Handler: ohne Produkt-DFA dasselbe Urteil** (8.7, 11.2;
/// SYN-035): `117_many_text_handlers` hat 66 Muster in einem Zustand, der
/// Codegen prueft jedes mit eigenem Durchlauf. Der erste passende Handler
/// nimmt das Element, nativ wie im Interpreter: Tick 1 bis 64 die Handler 0
/// bis 63, dann `w5x` das allgemeine `w{_}` (65) statt `w5`, `n65` den
/// Platzhalter (64, Wert 65), `w99` wieder 65 und `zz` den Catch-all (66,
/// ein Fehlgriff).
#[test]
fn more_than_64_text_handlers_judge_like_the_interpreter() {
    let Some(clang) = common::clang() else { return };
    let name = "117_many_text_handlers.takt";
    let p = corpus(name);
    let interpreted = interpret(&p, 70).trace.render();
    let at = |tick: u64, output: &str| -> Option<String> {
        let head = format!("t={tick} out {output} ");
        interpreted.lines().find_map(|l| l.strip_prefix(&head).map(str::to_string))
    };
    for tick in 1..=64u64 {
        assert_eq!(at(tick, "hit"), Some((tick - 1).to_string()), "Tick {tick}:\n{interpreted}");
    }
    for (tick, output, want) in [
        (65, "hit", "65"),
        (66, "hit", "64"),
        (66, "value", "65"),
        (67, "hit", "65"),
        (68, "hit", "66"),
        (68, "misses", "1"),
    ] {
        assert_eq!(at(tick, output).as_deref(), Some(want), "t={tick} {output}:\n{interpreted}");
    }
    let native = common::run_native_all(&clang, &p, name, 70).unwrap_or_else(|e| panic!("{e}"));
    let diffs = compare(&interpreted, &native);
    assert!(diffs.is_empty(), "{diffs:?}\n--- nativ ---\n{native}");
}
