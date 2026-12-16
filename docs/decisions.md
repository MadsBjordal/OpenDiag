# Decisions

| Date | Decision | Why |
| --- | --- | --- |
| 2026-10-19 | Windows and Android are first-class at launch; Linux/macOS/iOS later (owner's confirmed architecture). | Owner's priority. |
| 2026-10-19 | Tauri 2 + React/TypeScript UI, Rust engine. | One UI codebase for Windows and Android; hardware code in Rust; small installers. Flutter + FFI was the alternative (see architecture.md). |
| 2026-10-19 | Synchronous engine with timeouts, run on a worker thread. | ELM327-class adapters are strict request/response devices. Simpler to reason about, test and port. |
| 2026-10-19 | Android USB and Bluetooth Classic through a small Kotlin plugin moving bytes; the ELM327 driver stays in Rust. | Android USB host and Bluetooth APIs are Java-only; keeping protocol logic in one place keeps behaviour identical on both platforms. |
| 2026-10-19 | `usb-serial-for-android` (MIT) for USB chips on Android. | Mature driver set for FTDI, CH34x, CP210x, PL2303, CDC-ACM. |
| 2026-10-19 | BLE adapters: planned, not in Phase 1. | Each adapter family uses its own GATT service; we will only add documented ones. |
| 2026-10-19 | One PID per live-data request, at least 25 ms between requests. | Multi-PID requests are badly supported by clones; spacing protects slow adapters and buses. |
| 2026-10-19 | Clearing codes requires: accepted risk notice, a saved snapshot, an explicit confirmation of a plan less than 5 minutes old, engine off (rpm = 0 when readable), battery ≥ 11.0 V when readable, no recent link errors. | Software safety, not just a disclaimer. |
| 2026-10-19 | Compatibility verification is capped: local = `unverified_local`, approved submission = `community_tested`, imported snapshot ≤ `community_tested` until signed snapshots exist. | Nothing becomes "verified" by being copied. |
| 2026-10-19 | Licence: GPL-3.0-or-later for code; definitions and compatibility data CC0-1.0; contributions under the DCO. | See licensing.md. |
| 2026-10-19 | Reports export as PDF (built-in writer), JSON, CSV and HTML; VIN masked by default. | Offline on every platform without a PDF library; privacy by default. |
| 2026-10-19 | Connector catalog (`definitions/connectors.json`) with sources and confidence; low-confidence entries carry no pin table; no blink-code meanings shipped (the user copies them from their manual). | Many vehicles do not have the 16-pin socket; we must say so honestly without inventing pinouts. |
| 2026-10-19 | Next connectivity priority after Phase 1: a raw K-line interface driver. | It unlocks most pre-Euro 5 motorcycles (Honda, Suzuki, Kawasaki, Yamaha) and older cars. |
| 2026-10-19 | Raw K-line driver behind a shared `Driver` interface; OpenDiag drives fast init and 5-baud init itself through serial break. | The engine's workflows work unchanged over ELM327 and K-line cables; break control works on FTDI cables on Windows, Linux and Android. |
| 2026-10-19 | Honda motorcycle K-line only as an experimental, expert-only, read-only mode (wake-up + raw table reads) with its own allowlist (`may_send_honda`). | Only open-source sources exist and they disagree; no decoding until verified on a real bike. |

## Hardware test assistant (2026-10-20)

The 9 Phase 1 hardware tests are run from a page in the app (`pages/HardwareTest.tsx`)
instead of only from the written checklist, so the owner and testers do not have to
submit results by hand. Automatic checks decide their own result; manual checks are
yes/no questions. Results go through the new `record_test` command into the same
per-OS compatibility records as before (simulated connections stay "Simulated").
Steps 8 (offline) and 9 (disconnect) have no catalog function, so they appear only
in the copied report.

## J1939 read-only support (2026-10-20)

J1939 is read through the ELM327's protocol A rather than a separate driver:
the ELM327 does the transport-protocol handshake and the byte reversal of PGN
requests itself (datasheet "Using J1939"). OpenDiag listens (`AT MP`) for
broadcast data and only *requests* the five read-only groups on the safety
list (`may_request_pgn`); DM3/DM11 (clear codes) are refused. Decoding lives in
its own pure crate (`opendiag-j1939`) so a future raw-CAN driver can reuse it.
Only parameters published in the open FMS Standard are decoded; other SPNs are
shown as numbers rather than guessed. Spaces on and `AT JHF0` are used in J1939
mode; the parser also reads the default header format for adapters without JHF.

## Update prompt instead of silent updates (2026-10-20)

The owner chose prompts: the app checks GitHub releases at start (on by default,
switch in Settings) and offers "Update now"; nothing installs without a press,
and never while a vehicle is connected (Windows closes the app to install).
Windows runs the NSIS installer after checking GitHub's SHA-256 digest (no
separate updater signing key yet); Android opens the APK download, because
outside Google Play an app cannot install itself silently. Android release
builds are signed with one project key from GitHub secrets so updates install
over the previous build; release builds are not minified (Tauri finds plugin
classes by name). The update code lives in the app shell, not the engine, so the
engine stays offline.

## Opt-in result sharing (2026-10-20)

The owner wants OpenDiag to learn from other people's diagnostics. Chosen:
opt-in (asked once, every share previewed and confirmed), compatibility results
plus fault codes and freeze frames (no live data, no free text, never the full
VIN; the WMI identifies only the manufacturer), and public summaries only (raw
shares visible to the owner). The receiver is a Cloudflare Worker + D1 in
`services/feedback` (the owner's DNS is already at Cloudflare; free tier; no
server to maintain). A combination or code is published only after two
separate shares, to avoid exposing a single vehicle. Shares come back to the
app as a compatibility snapshot (format already used for offline snapshots) and
are capped at `community_reported`, so the honesty rules hold. Users can delete
their shares with a token kept only on their device.

## Fault code titles from an open dataset (2026-10-21)

The owner asked for descriptions of all fault codes after the first real scan
showed "No description available". Writing thousands of titles by hand risks
errors, so OpenDiag imports the MIT-licensed dtc-database: 9,075 generic titles
(only SAE J2012 generic ranges; the source mislabels some manufacturer codes as
generic) and 6,490 manufacturer-specific titles for 31 makes (definitions only;
cause lists, the make-less "OTHER" group and a mis-copied Infiniti list are left
out). Curated explanations (causes, tests, advice) still come first; titled-only
codes say that no detailed guidance exists yet; manufacturer meanings need the
make (VIN or My Garage) and are labelled "not verified".

## Lists from outside services are sorted by us (2026-10-21)

GitHub's release list is not in date order: on 2026-10-21 it returned test
builds 9, 8, 7, 6, 5, **10**, 4. The update check (`update.rs` `choose()`)
and the download page took the first entry, so Test builds 9 and 10 never
offered Test build 10. Both now pick the newest by `published_at`, and a test
replays that exact order. The owner has seen the same kind of mistake in
other projects, so it is a rule in every project's CLAUDE.md: never rely on
the order an outside service returns; sort by the date or version yourself
and test with a shuffled list. Builds made before the fix cannot find newer
builds and must be installed once by hand (Test build 11).

## Misfire counts per cylinder from service 06 (2026-10-22)

The Misfires page reads the misfire monitor's test results (SAE J1979 /
ISO 15031-5 OBDMIDs A2–AD = cylinders 1–12, test ID 0C = this or the last
drive, 0B = weighted average of the last ten drives, unit 24 = counts). Only
the CAN format is decoded: on K-line and J1850 service 06 is manufacturer
defined, so the page says it cannot read them there. Supported groups are asked
once per connection; each refresh then asks one request per cylinder. Read only
(service 06 is in the safety policy's read-only list). Status: implemented,
not hardware-verified; the simulated car misfires on the cylinder named in its
P030x code.

## EV battery readings from community definitions (2026-12-11)

The EV battery page reads the Renault Zoe phase 1 battery controller (LBC,
7BB/79B) and EV controller (EVC, 7EC/7E4) with the definitions published by
the CanZE project (GPL-3.0-or-later, the same licence as OpenDiag; pinned to
commit e9554a6, file names and URL in `crates/opendiag-knowledge/data/ev-battery.json`).
Only read services are used: KWP2000 service 21 with a one-byte local
identifier (added to the safety policy's read-only list) and UDS 22. No
diagnostic session is opened. Reaching one module needs the adapter to set
header, receive filter and flow control (ATSH/ATCRA/ATFCSH/ATFCSD/ATFCSM),
done by the new `Driver::request_to`, which goes through `may_send` like every
other request and puts the adapter back to normal OBD addressing afterwards.
Adapters that refuse those commands get a clear "this adapter cannot" message.
The definitions are data, so other cars can be added the same way, each with
its source. Status: implemented, not hardware-verified (both Zoe batteries
available to the owner for testing); the simulator profile "sim-zoe" has one
weak cell.

**Update 2026-12-15:** a real Zoe phase 1 answered OBD on CAN 29 bit,
500 kbaud (modules 18DAF1DA/DB), while the battery units use 11-bit
identifiers on the same bus. `request_to` now switches the adapter to the
11-bit protocol at the same speed (ATSP6) for the targeted requests and back
(ATSP7 + ATSH18DB33F1) in `untarget`, as CanZE does. The simulated Zoe now
answers OBD on 29 bit and ignores OBD requests while the adapter is left on
11 bit, so the engine test proves the switch back.

**Update 2026-12-15 (odometer):** the EV battery page also reads the car's
odometer from the vehicle controller (UDS `22 20 06`, bits 24–47, km; CanZE
`_Fields.csv` "Total vehicle distance", `Sid.EVC_Odometer`) and compares it
with the battery controller's own km (`21 61`). Within 1,000 km or 2 % = the
same; far fewer on the battery = most likely fitted later; more = from a car
that drove further, or a replaced odometer/controller. Shown as a hint, never
as proof. Counters over 2,000,000 km are treated as read errors (Car Scanner
showed 16,757,605 km on one Zoe) and not compared. CanZE's per-unit file puts
battery mileage at bits 88–119 and its summary file at 96–119; they agree
whenever the km fit in 24 bits, so 96–119 stays.

## Model year only where the VIN carries one (2026-12-15)

ISO 3779 makes the model year (10th character) optional; only North American
rules (49 CFR 565) require it, with the check digit. A real Renault VIN was
shown as "2006 or 2036". `vin::model_years_of` now gives a year only for
North American VINs (first character 1–5) or VINs with a valid check digit,
otherwise "not in the VIN". Of the two years a code can mean, years more than
one year ahead are dropped, and on North American VINs a letter in position 7
means 2010 or later, a digit 2009 or earlier.

## Zoe phase 2 and choosing the definition automatically (2026-12-15)

The owner's Zoe (described as a 22 kWh car with a 41 kWh battery fitted) gave
no answer to the phase 1 definition. Its OBD scan answered from 18DAF1DA and
18DAF1DB, which CanZE's `ZOE_Ph2/_Ecus.csv` lists as the phase 2 vehicle
controller and battery controller; Car Scanner's readings from it (SOH with
two decimals, temperatures in 1/16 °C) match the phase 2 field formats too.
So the car's electronics are phase 2, whatever was fitted.

Added `renault-zoe-ph2` from CanZE's phase 2 files: 29-bit addressing
(18DADBF1/18DAF1DB, 18DADAF1/18DAF1DA), UDS 22 reads only, one data id per
cell (229021–229083, skipping the support-list ids 9040/9060/9080, as
CanZE's `_Fields.csv` maps them), temperatures 229131–22913C. CanZE's own
phase 2 mapping marks the battery's km as not available; `2291CF` is read
but impossible values (Car Scanner showed 16,757,605 km) are dropped with a
note. `request_to` now also addresses 29-bit units (ATCP + ATSH 6 hex +
ATCRA/ATFCSH 8 hex), switching 11↔29 bit at the same speed and back.
The page's default is "auto": definitions addressed like the car's OBD are
tried first, the first one whose battery controller answers is used.

## 2026-12-15: No model year from European VINs

A real Renault Zoe had a valid VIN check digit, yet position 10 gave 2006. A valid check digit is not proof the maker codes the year there, so VINs starting S to Z (Europe) never give a model year. Other non-North-American VINs still need a valid check digit.

## 2026-12-15: More Zoe phase 2 battery data, and identification texts

The phase 2 definition gains 25 read-only values and three identification texts (BIN, TIN, FIN) from CanZE's LBC_Fields.csv. Texts are new to the EV definitions (`texts`): the answer's bytes after the header, shown only when plain ASCII, so a binary answer is never passed off as a number. The battery's ID and its time since first power-up help with the "original battery?" question. Values CanZE marks as enums or bit flags (relays, interlock, balancing switches) are left out.

## 2026-12-15: Renault whole-car scan

The owner asked for "all the information from the Renault, not just the battery". CanZE's `_Ecus.csv`, `<unit>_Fields.csv`, `_Dtcs.csv` and `_Tests.csv` (GPL-3.0-or-later, commit e9554a6) are converted by `scripts/gen_renault.py` into `crates/opendiag-knowledge/data/renault/zoe-ph1.json.gz` and `zoe-ph2.json.gz` (gzip, deterministic: mtime 0), because the uncompressed files are several MB. Only read services are kept (21xx and 22xxxx requests; fault codes with 19 02). Values are decoded exactly as CanZE does: bits from the answer's first byte, (raw − offset) × resolution, signed / text / hex options, lists of labels.

Many units only answer after a diagnostic session. Opening one is a request that changes the unit's state, so it goes through `opendiag-safety`: `authorize_session` grants only the read sessions 10 C0 (Renault) and 10 03 (UDS extended), only when the person confirmed, and the engine closes the session again (10 81 / 10 01) when the unit is done. A read is tried without a session first; the session is opened only when the unit refuses or stays silent. Units that do not answer at all are skipped after their first silent identity read, so a scan of absent units is quick. Clearing codes is not part of this. Status: simulated only, until a real car has been scanned.

## 2026-12-15: Buying a car check

The owner asked for a page for a car they plan to buy: checks the readings can answer are ticked off automatically, the rest is manual, with a score of 0 to 100. The rules live in `apps/ui/src/buyCheck.ts` (pure, tested): each check has a weight; Good counts 1, Concern 0.5, Problem 0, Skip and unanswered checks do not count; the score is the weighted share of the answered checks, and a Problem on a critical check (VIN differs from the papers, the car reports fewer kilometres than the advert) caps it at 30. Coverage (how much of the weight was answered) is shown next to it, so a high score from three answers is not mistaken for a full inspection. A manual answer always wins over a reading. The manual checks come from Renault's pages, motoring journalists and owner forums; no Renault technician's checklist could be found. Answers are kept in the browser's local storage only.

## 2026-12-16: Crash and safety check (Renault)

For a crash-damaged Zoe the owner asked what else the car could tell. CanZE lists values that answer it directly: the vehicle controller's memorised crash level 1 (medium) and 2 (violent), "a crash occurred", the fuse box's crash detection, the high-voltage insulation level and the two insulation alerts, the measured insulation resistance (vehicle and battery controllers), and the kilometres in the vehicle controller and the instrument panel. `apps/ui/src/renaultCrash.ts` lists them per car (exact CanZE names, read with the normal read-only requests) and judges them: a violent crash is a problem, a medium one a concern; only the car's own insulation alarm is a problem (it is Renault's judgement), a low measured resistance is at most a concern because its scaling is not yet confirmed on a real car (guide: ISO 6469-3, 100 ohm/V minimum, 500 ohm/V usual); kilometres that differ by more than 1 % (at least 200 km) between units are a concern. The page says that a remembered crash says nothing about the repair, and no memory does not prove no crash.

