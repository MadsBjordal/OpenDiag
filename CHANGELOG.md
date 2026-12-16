# Changelog

What changed in each OpenDiag build, newest first: **Added**, **Changed**,
**Fixed** and **Removed**. The installed app shows the newest section as
"What's new" when it offers an update. Downloads: <https://opendiag.stencilshot.com>.

Statuses such as "not hardware-verified" are explained in
[docs/compatibility.md](docs/compatibility.md).

## Unreleased

Nothing yet.

## Test build 27 (2026-12-16)

### Fixed

- Renault whole car: fault codes are now read from every unit. Most units answer with their own status mask, and the app took that as no answer, so they showed no fault codes and units such as the airbag looked missing.

## Test build 26 (2026-12-16)

### Added
- **Crash and safety check for the Renault Zoe** (part of "Scan all units" on Renault: whole car, and of "Read the car" on Buying a car). It reads what the car's own units remember about a crash (medium or violent), the high-voltage insulation (the car's own insulation alarm and the measured resistance) and the kilometres stored in several units, and explains each in plain words. Buying a car gets three new checks from it: crash memory, high-voltage insulation (an insulation fault caps the score) and kilometres agreeing between units. Not yet confirmed on a real car.

## Test build 25 (2026-12-15)

### Changed
- **Renault: whole car, live values:** search in English or French. Typing "service" also finds Renault's French "Entretien" values, "odometer" finds "Odometre", and the other way round; accents do not matter. French value names get a short English hint underneath (for example "≈ service · oil change · days").

## Test build 24 (2026-12-15)

### Added
- **Renault: whole car** (new page): reads every control unit of a Renault Zoe (phase 1 and 2), not only the engine and battery. It shows fault codes with their descriptions (failing now, confirmed, warning light), each unit's identification (part numbers, software, serial numbers) and live values per unit, with a search box. Save as JSON. It asks once before opening the read-only diagnostic sessions some units need. Unit definitions come from the CanZE project. Not yet confirmed on a real car.
- **Buying a car** (new page): a checklist for a car you are thinking of buying, with a score from 0 to 100. "Read the car" ticks off what the car itself can tell (fault codes in every unit, VIN against the papers, kilometres against the advert, battery health, cell balance, 12 V voltage, self-tests); you answer the rest (charging, brakes, tyres, body, paperwork…) as Good, Concern, Problem or Skip. A failed VIN or kilometre check caps the score. Your answers stay on the device until you start a new check. Save as JSON.

### Changed
- **EV battery: the Renault Zoe phase 1 reading is confirmed on a real car** (a first-generation Zoe, read directly because it does not answer OBD-II). The page now says so. The phase 2 core readings were confirmed earlier on another real Zoe.

## Test build 22 (2026-12-15)

### Fixed
- **EV battery on cars that do not answer OBD-II** (such as the first Renault Zoe): connecting said "UNABLE TO CONNECT" and the battery could not be read. The EV battery page now talks to the battery directly even when the car does not answer standard OBD-II, and the Connection page offers "Read the battery" for electric cars.

## Test build 21 (2026-12-15)

### Added
- **EV battery, Zoe phase 2: much more from the battery controller.** A new "Battery identity and age" card shows the battery's own identification numbers (they move with the battery, so they help tell whether it is the car's original), how long since the pack was first powered up, and the energy available now. A new "More from the battery controller" card lists internal resistance, State of Health by power, the power limits right now, current, real and min/max state of charge, min/max temperatures, cooling and board temperature, 12 V supply, regeneration energy, external charges and cell-balancing totals. All read only, from CanZE's definitions; not yet tried on a real car.

## Test build 19 (2026-12-15)

### Fixed
- **Model year from the VIN** is no longer taken from European VINs (Renault, VW, Mercedes and others) even when the check digit is valid: a real Renault Zoe showed 2006. The report now says "not in the VIN".

## Test build 18 (2026-12-15)

### Added
- **EV battery: "Original battery?" on batteries without their own km** (such as the Zoe phase 2): compares the energy the battery has given since new with the car's odometer. Far too little energy for the km means the battery was most likely fitted later. The car's odometer is shown either way.

### Fixed
- **EV battery: Save as JSON** now says where the file was saved (Documents\OpenDiag on Windows) and gives each save its own name with date and time, instead of silently overwriting the last one.
- Rows the battery does not report (such as fast charges on some batteries) are left out instead of showing "–".

## Test build 17 (2026-12-15)

### Added
- **EV battery: Renault Zoe phase 2** (2019 on). A Zoe that answers from modules 18DAF1DA and 18DAF1DB is read with CanZE's phase 2 definitions: State of Health, state of charge, all 96 cells, 12 temperatures, the car's odometer, energy and charge counters. The page now finds out by itself which Zoe it is ("Find out automatically"). Not yet tried on a real car.

### Changed
- A km counter that gives an impossible value (millions of km) is left out with a note instead of being shown.

## Test build 16 (2026-12-15)

### Fixed
- **Model year from the VIN** is no longer guessed where the VIN does not contain one: European makers such as Renault often use that character for something else, so the report now says "not in the VIN" instead of "2006 or 2036". Where the VIN does carry a year, impossible future years are left out, so usually only one year is shown.

## Test build 15 (2026-12-15)

### Added
- **EV battery: "Original battery?"** compares the car's odometer with the km the battery itself has recorded. A battery with far fewer km than the car was most likely fitted later (replaced or upgraded). It also shows the battery's average use per 100 km. Not yet tried on a real car.

## Test build 14 (2026-12-15)

### Fixed
- **EV battery** now works on a Zoe whose OBD answers on 29-bit CAN (as the first real Zoe did): the adapter switches to 11 bit for the battery readings and back afterwards. Before, the page said it was probably another car.

## Test build 13 (2026-12-11)

### Added
- **EV battery** page for the Renault Zoe phase 1 (22 kWh and 41 kWh batteries): State of Health, state of charge, all 96 cell voltages with the lowest and highest cell, the difference between cells, module temperatures, and the battery's charge history. Read only. Needs an adapter that can talk to one module at a time (a good ELM327; most cheap clones cannot). Definitions from the open-source CanZE project. Not yet tried on a real car.

## Test build 12 (2026-10-22)

### Added
- **Misfires** page: the engine computer's misfire counters per cylinder (OBD service 06), refreshed every 2 seconds, with what was added since you pressed Start and the average of the last 10 drives. Cars on CAN only (most from about 2008); many diesels do not report them. Not yet tried on a real vehicle.

## Test build 11 (2026-10-21)

### Fixed
- The update check and the download page now find the newest build by date. GitHub lists releases in an odd order, so Test builds 9 and 10 did not offer Test build 10. **Install this build once from opendiag.stencilshot.com**; updates work by themselves after that.

## Test build 10 (2026-10-21)

### Added
- **Suggest a feature** page: send a feature request or report a problem from inside the app. It becomes a public issue on GitHub (labelled "feature request" or "bug") that you can follow; no GitHub account needed.
- This changelog, and **What's new** in the update prompt.

## Test build 9 (2026-10-21)

### Fixed
- Sharing: the *Share this result…* button no longer does nothing silently when "standard or modified" has not been chosen; it says what to choose. *Send* shows "Sending…".
- Hardware test: a vehicle that reports no VIN is recorded as "not supported by this vehicle" instead of asking whether the VIN matches; a vehicle that stored no freeze frame is noted, not counted as a failure.

### Changed
- The community data service is pinned to its database, so updates of the service can never start an empty one.

## Test build 8 (2026-10-21)

### Added
- Descriptions for about 9,900 fault codes: the standard title of every generic code (9,075) and manufacturer-specific meanings for 31 makes (6,490), from the MIT-licensed dtc-database. Manufacturer meanings use the make from the VIN or My Garage and are marked "community dataset, not verified".
- Full explanations for the crankshaft and camshaft sensor codes (P0320–P0322, P0336–P0339, P0341–P0344), found on the first real scan.

## Test build 7 (2026-10-21)

### Added
- Silent updates on Windows: *Update now* installs in the background and reopens OpenDiag.

### Fixed
- The Vgate vLinker FS USB (and other adapters that answer some identification commands with "?") is accepted.

## Test build 6 (2026-10-21)

### Changed
- When no adapter answers, the error lists what arrived at each connection speed, and the speed check is more patient.

## Test build 5 (2026-10-21)

### Fixed
- USB adapters that do not call themselves "ELM" or "STN" are recognised (Windows and Android); 1 and 2 Mbit/s are tried as well.

## Test build 4 (2026-10-20)

### Added
- Sharing asks whether the vehicle is standard or modified; modified vehicles are counted separately in the community data.

## Test build 3 (2026-10-20)

### Fixed
- ELM327-compatible adapters that name themselves differently are accepted.

## Test build 2 (2026-10-20)

### Added
- Update prompt: the app checks GitHub for a newer build at start (can be switched off in Settings → Updates).
- Opt-in anonymous result sharing, with a preview of exactly what is sent and deletion in Settings → Sharing; community summaries ("Seen by others").

### Changed
- The Android app is signed with the project's own key and is about 23 MB instead of 156 MB. Uninstall Test build 1 once before installing.

## Test build 1 (2026-10-20)

First public test build.

### Added
- Generic OBD-II diagnostics: fault codes (stored, pending, permanent), readiness, freeze frame, live data, vehicle information.
- Clearing emissions codes with safety checks (engine off, codes saved first, explicit confirmation).
- Adapters: USB, Bluetooth Classic and Wi-Fi ELM327/STN adapters; raw K-line (KKL/FTDI) cables with fast and 5-baud wake-up; an experimental Honda motorcycle K-line mode.
- Trucks, buses and machines (SAE J1939): codes and engine values, read only.
- Reports (PDF, JSON, CSV, HTML), My Garage, guided troubleshooting, the compatibility database, the connector finder (54 connector types) and a blink-code reader.
- The hardware test assistant and a simulator for trying everything without a vehicle.
