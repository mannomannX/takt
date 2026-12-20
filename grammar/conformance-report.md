# Takt — Konformitätsbericht (`takt bench --conformance`)

Normative Spezifikation des Berichtsformats in
`crates/takt-conformance/src/report.rs` (Referenz 13.8; Plan `plan/m10.md`,
Abschnitt 2.2 und 2.10).

Der Bericht ist das **Protokoll einer Messung**: Er sagt, wann, auf welchem
Board, in welchem Profil und mit wie vielen Wiederholungen gemessen wurde und
wie die Messwerte streuten. Die Hardware-Konfiguration (`takt-hw`, 8.10) trägt
das **Ergebnis**, das der Compiler liest. 13.8 legt die Richtung fest: Der
Bericht ist die Quelle, die Konfiguration die Ableitung, und `takt bench`
schreibt beide in einem Lauf, damit sie nicht auseinanderlaufen. Wer eine Zahl
der Konfiguration anzweifelt, findet hier, wie sie entstand.

## R1 Aufbau

Die erste nicht leere Zeile ist `# takt-conformance <version>`. Danach folgen
Abschnitte in eckigen Klammern mit Zuweisungen `schlüssel = wert`. Leerzeilen
und alles ab `#` sind Kommentar. Texte stehen in Anführungszeichen, Zahlen
ohne, Streuungen als `min mean max` in Zyklen des Kerns, Zeiten in
Pikosekunden.

Ein Leser nimmt jede Version bis zu seiner eigenen und lehnt eine neuere ab
(11.3). Version 2 (M11 Schritt 12) kam mit dem Messprogramm als Baustein:
`suite` und `placements` im Lauf, `overhead` in der Kalibrierung, `function`
und `placements` je Probe; eine Datei der Version 1 kennt sie nicht. Version 3
(FB-513) führt die Stack-Reserve je Form, Version 4 (M11 Schritt 15) das Urteil
der Portprüfung je Port, Version 5 (M11 Schritt 23) darin den Speicherschutz,
Version 6 (FB-860) ohne Zeitgarantie deren Grund, Version 7 (M11 Schritt 16)
den Eintrittsaufwand je Form.
Er ist streng: Ein unbekannter Abschnitt oder Schlüssel ist ein Fehler
mit Zeilennummer — ein Bericht ist ein Beleg, und ein still überlesenes Feld
wäre einer weniger.

## R2 Abschnitte

| Abschnitt | Einmal | Schlüssel |
|---|---|---|
| `[run]` | ja | `date` (`"JJJJ-MM-TT"`, UTC), `board`, `target` (Zielklasse wie `takt build --target`, 12.8), `profile` (12.8), `tool` (Werkzeug mit Version), `core_hz`, `runs` (Messungen je Kern und Lage), `suite` (Kennung der Kerne des Messprogramms), `placements` (die Lagen als Verschiebung des Programms in Byte, FB-367) |
| `[calibration]` | höchstens | `t_io_ps` (7.2), `stretch` (Bruch `z/n`, `1/1` ohne Streckung), `stack_reserve` (Byte, 12.3; fehlt ohne Messung), je Form `stack_reserve_<form>` und `entry_ns_<form>` (der eigene Kern ohne Zusatz; der Weg vom Alarm bis zum Beginn des Ticks in Nanosekunden, 12.11), `subnormal_failures` (4.2), `overhead` (Zyklen zweier Lesungen des Zählers, von jeder Reihe abgezogen) |
| `[probe <name>]` | je Gewicht | `function` (nur bei der Mathematik: die Funktion des teuersten Aufrufs), `ps` (Gewicht vor der Streckung), `ops` (Unterschied der Operationen zwischen kleinem und großem Kern), `small`, `large` (Streuungen über alle Lagen), `placements` (das Gewicht je Lage in Pikosekunden, wenn in mehreren gemessen) |
| `[check <name>]` | je Kern | `measured_ps` (Maximum), `bound_ps` (`Σ N_c · c_target[c] + T_IO` der gestreckten Tabelle, dazu das Mehrgewicht jeder Division, jedes `fma` und jeder Wurzel, 7.2) |
| `[kernel <name>]` | je Referenzkern | `takt`, `c` (Streuungen), `same_digest` (`true`/`false`), `implicit_checks` (3.4) |
| `[native <name>]` | je kuratierter Native | `vectors` (gerechnete Vektoren aus `grammar/takt-native.md`), `same_result` (`true`, wenn jedes Ergebnis dem des Wirts gleicht), `stack` (größter gemessener Bedarf je Aufruf in Byte), `contract` (die Zusage `stack`, 4.5) |
| `[corpus]` | höchstens | `programs`, `deviations` |
| `[port <name>]` | je Port | `date` (`"JJJJ-MM-TT"`, Tag des Urteils), `passed` (`true`, wenn `takt port-test --judge` die Ausgabe annahm), `ticks` (Zeitzeilen ohne die ersten beiden), `drift_median_ns`, `drift_late_ns` (der späteste Tick über dem Median), `jitter_ns` (größte Verlängerung eines Tickabstands, wie `takt bench` sie rechnet), `foreign_rounds`, `foreign_errors` (Runden der fremden FPU-Last und davon falsche), `longest_job_ticks` (Start bis Fertigstellung), `stack`, `job_stack` (je Tiefe und Schranke in Byte), `job_stack_shared` (`true`, wenn die Jobs auf dem Schritt-Stack rechnen und seine Schranke sie deckt; dann fehlt `job_stack`), `journal_writes`, `protection` (der Speicherschutz aus der Kopfzeile `Schutz` des Laufs, 12.11: `"Fenster"`, `"Partition"` oder `"keiner"`), `untimed` (ohne Zeitgarantie der Grund aus der Kopfzeile `Zeit: ohne Garantie:` des Laufs; Überläufe und verspätete Ticks sind dann gemessen, nicht bewertet, 13.8); was die Ausgabe nicht nannte, fehlt |

`<name>` einer Probe ist der Schlüssel der Hardware-Konfiguration (`i32`,
`mem`, `f64_div`, `f32_fma`, `f64_sqrt`); ein Kern heißt wie im Protokoll des
Messprogramms, nach seiner Probe mit `_small` oder `_large` oder nach dem
Referenzkern aus 13.8. Ein Port heißt nach seiner Form und, wo es mehrere gibt,
seinem Rahmen (`interrupt`, `poll`, `rtic`, `embassy`); `takt port-test --judge
LOG --port NAME --conformance DATEI` ersetzt sein Urteil, und `takt bench`
behält die Urteile, wenn es den Bericht neu schreibt.

## R3 Was ein Bericht zusagt

- **Jeder gemessene Kern liegt unter seiner Schranke**: `measured_ps ≤
  bound_ps` in jedem `[check]`. Das stellt die Streckung sicher; ein Bericht,
  in dem es nicht gilt, ist ein Fehler des Werkzeugs.
- **Das Verhältnis Takt zu C ist nur mit `same_digest = true` eine Aussage
  über die Sprache.** Weichen die Werte ab, rechneten Kern und Referenz
  Verschiedenes.
- **`subnormal_failures = 0`** heißt: Der Kern rechnet mit Subnormalen, wie
  4.2 es verlangt. Jede andere Zahl ist ein Befund gegen die Laufzeit (sie
  schaltet Flush-to-Zero aus) oder gegen den Kern.
- **Eine Native bleibt in der kuratierten Menge**, wenn `same_result = true`
  und `stack ≤ contract` (13.8, 4.5). Sonst ist das ein Befund gegen die
  Implementierung oder gegen ihre Zusage.
- **Ein Port gilt mit `passed = true`** (12.11): Trace gleich dem
  Interpreter, `foreign_errors = 0` bei mindestens einer Runde je Tick,
  `longest_job_ticks ≥ 2` ohne verspäteten Tick, beide Stacks unter ihrer
  Schranke oder die Jobs auf dem Schritt-Stack, `journal_writes ≥ 1`, ein
  Speicherschutz, dem kein Nachweis des Kopfs widerspricht. Drift und Jitter
  sind gemessen, nicht bewertet; der Speicherschutz ist genannt, nicht
  bewertet: `keiner` besteht wie `Fenster`, und der Bericht zeigt es.

## R4 Vektor

```text
# takt-conformance 7
[run]
date = "2026-09-25"
board = "stm32f401"
target = "thumbv7em"
profile = "baremetal"
tool = "takt 0.1.0"
core_hz = 84000000
runs = 200
suite = "3f2a9c0d11e4b7a8"
placements = 0 8 24

[calibration]
t_io_ps = 5000
stretch = 21/20
stack_reserve = 1432
entry_ns_interrupt = 4300
subnormal_failures = 0
overhead = 6

[probe i32]
ps = 11905
ops = 192
small = 100 101 110
large = 292 293 300
placements = 11905 11905 11905

[probe f64_math]
function = "acos"
ps = 1008345000
ops = 8
small = 170000 170100 170400
large = 848000 848300 848900

[check i32_large]
measured_ps = 3571500
bound_ps = 3600000

[kernel crc32]
takt = 9000 9010 9050
c = 8800 8800 8820
same_digest = true
implicit_checks = 2

[native sha256]
vectors = 9
same_result = true
stack = 312
contract = 512

[corpus]
programs = 44
deviations = 0

[port interrupt]
date = "2026-10-11"
passed = true
ticks = 2998
drift_median_ns = 3100
drift_late_ns = 2400
jitter_ns = 2200
foreign_rounds = 41000
foreign_errors = 0
longest_job_ticks = 4
stack = 3900 4500
job_stack = 1100 2700
journal_writes = 1
protection = "Fenster"

[port posix]
date = "2026-10-21"
passed = true
ticks = 1998
drift_median_ns = 60600
drift_late_ns = 1446000
protection = "keiner"
untimed = "kein PREEMPT_RT"
```

Geprüft von `report::tests::a_report_round_trips` (Schreiben und Lesen
ergeben denselben Bericht) und `an_unknown_key_is_an_error_with_its_line`.
