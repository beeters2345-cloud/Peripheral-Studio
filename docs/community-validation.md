# Community hardware validation

Most supported models were built from documentation and tested with simulated devices only. Owners can find out whether they work. This page describes the test in the app, how a report is submitted, and how reports are reviewed.

## In the app today

1. The owner turns on Sync for an untested model (Latest Release only).
2. **Test this device** lights one light at a time in dim colours and asks what they see. Checking every light is optional.
3. The app shows the whole report as text before anything is saved.
4. **Save report** writes it where the owner chooses.
5. **Share on GitHub** explains that the form is public, copies the report and opens the form in the browser. The owner pastes and submits it from their own account. The app itself uploads nothing.

| In the report | Never in the report |
|---|---|
| Model name, USB ids, connection, firmware version | Serial number, device instance id |
| Interface numbers, number of lights, keyboard layout | User name, computer name, folders |
| The answers, optional notes, date, app version, system | Email address or account |

The app refuses to save notes that contain a folder path, a device instance id or an `@`. Names typed into the notes cannot be detected, so the owner reads the report first. A laptop's name is its model name.

## What a report proves

| Outcome | Meaning |
|---|---|
| `full_map` | Every light in the drawing was confirmed, all four colours were right and the device's own lighting came back |
| `first_light` | The same for a few lights |
| `incomplete` | The test was stopped early |
| `problem` | At least one answer was wrong |

A report is a claim by its sender. It never changes a status by itself, never allows a new command and never moves a model to Stable.

## How reports are handled

1. **Submit.** The owner opens a [Compatibility report](https://github.com/beeters2345-cloud/Peripheral-Studio/issues/new?template=compatibility_report.yml) issue. The form repeats that issues are public.
2. **Check.** A maintainer saves the report and runs `node community-kit/tools/check-report.mjs <file>`. It treats the file as data and runs nothing from it. There is no automatic processing of issues.
3. **Collect.** Accepted files go to `reports/<definition>/` without the sender's name.
4. **Review.** `check-report.mjs --summary reports/` lists models with at least two good reports, one of them `full_map`, and no problem. A maintainer checks that the reports come from different people.
5. **Promote.** A pull request changes the model from "untested" to "community". "Verified" stays reserved for tests by the project itself.
6. **Step back.** A new `problem` report puts the model back under review.

To remove a report, its sender asks in the issue. The file and the issue are then deleted; earlier Git history keeps a copy, and the form says so before submitting.
