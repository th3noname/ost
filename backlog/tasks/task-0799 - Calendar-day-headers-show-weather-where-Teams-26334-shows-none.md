---
id: TASK-0799
title: Calendar day headers show weather where Teams 26334 shows none
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-14T03:25:00Z'
updated_date: '2026-12-23T19:49:00Z'
labels:
  - calendar
  - weather
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST shows each day's weather in the Calendar's day headers when Calendar settings ▸ Weather is on (WeatherEnabled, the forecast from Outlook's WeatherService). Teams desktop 26334 shows none for OST Test 2, whose WeatherEnabled is on (OST draws it). The same goes for Teams on the web. The hosted calendar's gate, from its own code (owa.94462 module 862632, read over CDP on testpc2 on 2026-12-14 03:20-03:25 UTC / 2026-12-13 19:20-19:25 PT): weather isEnabled when UserOptions.WeatherEnabled != 1 (1 Disabled, 2 Enabled, 0 FirstRun), and isSupported only when the flight "cal-mf-calendarWeatherDetails" is on and neither host check holds. The two checks are module 392665's o() (privacy: "experiences that download online content" turned off: !downloadContentEnabled, or ExperiencesDownloadingContent off) and module 62254's T() (optional connected experiences off: !optionalExperiencesEnabled). isWeatherAvailableForDate then needs the day inside the multi-day forecast. One of these is false for test2 in Teams, so OST draws weather where Teams draws none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 OST follows Teams' exact weather gate: WeatherEnabled not Disabled, the flight cal-mf-calendarWeatherDetails on, and neither privacy switch off (experiences that download online content; optional connected experiences), each read for the account as the hosted calendar reads it
- [ ] #2 Checked against Teams desktop 26334 for an account with weather on
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23 (calendar agent): Teams' gate, read further in the hosted calendar's code (cached from cal44; names only):
- Flight cal-mf-calendarWeatherDetails, from the start-up's Features.
- Privacy: both checks apply only with the privacy-settings feature on. For a work account (not a personal Microsoft account), "experiences that download online content" isn't checked. Optional connected experiences is read from StartupData PrimeSettings ▸ PrivacyConfiguration ▸ settings.enableOptionalConnectedExperiences. When settings-privacySettingsRoaming is on, it's read from local storage or Outlook's roaming service instead.
- Module 202333 (the organization's optional-connected-experiences policy) passes whenever privacy roaming is off (module 998966). With roaming on, it reads a policy OST can't see.
- WeatherEnabled: 1 Disabled, 2 Enabled, 0 FirstRun. OST's old rule (!= 0) showed weather for "Disabled" and hid it for FirstRun.

Rule built (agreed with the coordinator), on local branch weather-gate-0799:
- The weather shows only when all of these hold: the flight is on, privacy roaming is off, enableOptionalConnectedExperiences is true, and WeatherEnabled isn't Disabled.
- Anything missing or unreadable hides it: no start-up, no Features, roaming on, a value that isn't a boolean.
- When hidden, no forecast request is made and no place is sent (QML's loadWeather already needs enabled; weather() now refuses too).
- From the start-up's answer, only the three booleans are kept. The test build logs names and booleans of privacy/connected-experience keys, for the live check.
- Not checked: the organization policy (202333) when roaming is on, because roaming on already hides the weather. "Download online content" isn't read, as Teams reads it only for personal accounts.
- Where Features sits in the answer isn't confirmed. The code takes the first Features within two levels, and the test build logs its path. The OST-only leg of cal56 confirms it.

Tests, 2026-12-23 (calendar agent):
- ghbuild harness-tests "api::calendar" (run 51289942420): 136 passed, 0 failed. That covers all 132 tests in calendar.rs and its two net-test files.
- Red drill, allows() always true (run 51295002422): exactly the three gate tests failed, the_weathers_gate_is_read_from_the_start_up_as_teams_reads_it, the_week_offers_the_weather_only_through_the_gate and outlooks_start_up_answer_sets_the_weathers_gate.
- AC #1 stays open until cal56's OST runs show where Features sits in a real StartupData answer, and what the three values are for test2. AC #2 needs an account that Teams shows weather for.

AC #2: no test account is known to get weather in Teams 26334 (OST Test 2 gets none in Teams desktop or on the web). If cal56's start-up read shows test2's gate shut as well, the next step is to look at whether a weather location set in Outlook on the web's Calendar settings turns it on, asked of the coordinator before anything outside the test accounts changes.

cal56 (2026-12-23 19:21 UTC, Teams 26334, test2): OST's start-up read test2's StartupData and the gate found nothing: flight None, roaming None, connected None, no Features key within depth 2. So the weather stays hidden and no forecast is asked for. PrivacyConfiguration is /owaUserConfig/PrimeSettings/Items/23: Value/settings/enableOptionalConnectedExperiences (null for test2) and an organization policy, Value/policy/allowOptionalConnectedExperiences (null for test2). OWA builds its flights from a list of enabled flight names (FEATURE_FLAGS_INITIALIZED; yC reads e.Features); where that list comes from is not yet found.

Condition (the coordinator, 2026-12-23): as long as the gate finds no flights, OST hides the weather for everyone, including people whose Teams shows it. That is the safe side but a step back for them, so the follow-up (the policy: allowOptionalConnectedExperiences false hides it; and the place the flights come from) must be on main before the next feature release.
<!-- SECTION:NOTES:END -->
