# Workbench 3 localization

## Runtime integration

- 250 translatable UI/report strings, English default plus the 23 existing
  translated resource directories. Branding and the safe `note.txt` filename seed
  are deliberately non-translatable.
- Text lives in the same `res/values*/strings.xml` files used by the rest of the
  manager. Existing upstream strings are preserved verbatim. No new language
  picker or custom language preference was introduced.
- `WorkbenchStrings` reads the Compose Activity context and observes
  `LocalConfiguration`. This respects the existing `LocaleHelper` overrides on
  Android 12 and earlier and `LocaleManager` on Android 13 and later.
- Date/time and decimal formatting use the selected resource locale, not the
  process-wide or system locale.
- Technical commands, JSON field names, daemon diagnostics, module IDs, user
  content, and previously saved profile names remain data, not translated UI.
- Root behavior, permissions, SELinux, manager trust and native daemon are
  unchanged. The packaged daemon was compared byte-for-byte with Workbench 2.

## Translation provenance and review status

Russian is the original feature text. The English default was reviewed and
corrected manually, including the safety and rollback wording. The other
translations are **automatic drafts**, prepared from that reviewed English source
with Google's public translation endpoint. Only UI catalogue text was submitted;
no code, signing material, user logs or user content was submitted.

Indexed placeholders and technical glossary terms are validated. Automatic
translation is not equivalent to native-speaker review, which is still needed.
Existing Crowdin project/server configuration was not changed or published.
Resource keys are ready for the usual string-file translation workflow.

## Files and regeneration

- App-ready Kotlin copies: `../WorkbenchScreen.kt`, `../WorkbenchStrings.kt`,
  `../../liptonsu-features/FlightRecorderPanel.kt`, and `../Home.kt`.
- `catalog.json`: source strings, format signatures and stable Android keys.
- `translations/`: cached drafts and the source text they were generated from.
- `baseline/`: original resource files, retained so old translations can be checked.
- `source/`: **historical migration inputs**, not current application sources.
- `extract.py`, `prepare.py`: one-off migration tools working from those historical
  inputs. Do not regenerate application code from them after functional changes
  without first updating/reviewing the migration inputs.
- `resources.py`: appends the feature keys to the baseline resource copies.
- `res/`: resulting full Android resource files.

## Validation performed

Ten localization tests cover resource completeness for all 24 configurations,
placeholder and glossary preservation, unchanged upstream resource prefixes,
untranslated daemon commands/JSON keys, resource reference resolution, absence
of hardcoded Russian feature literals and use of the locale-aware Activity context.

Release APK compilation succeeded. The compiled APK contains all 250 translated
feature keys in each of the 23 locale configurations plus the English default.
APK v2 verification and the pinned LiptonSU release certificate were checked.
Actual on-device language switching, long-text layout and RTL rendering have not
been exercised.
