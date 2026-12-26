# Mouse buttons and device identity: progress

Read this first to continue this work. Published on the `alpha` branch as an experimental prerelease (2026-12-26, at the owner's request), before any test on a real mouse.

## State (2026-12-25)

Everything below is written and tested against simulated devices. **No command of this work has been sent to a real mouse.**

| Part | Where |
|---|---|
| Registry of 92 Razer mice, 43 with buttons | `crates/ps-remap/src/models.json`, `registry.rs` |
| Assignments, protocol, write with check and rollback, simulated mouse, profiles | `crates/ps-remap` |
| Physical devices, linking, merging, undo with backups | `crates/ps-identity`; data in `<settings folder>/devices` and `backups/devices` |
| One card per device, pages offered | `crates/ps-discovery` (`by_identity`, `pages.rs`) |
| App service: apply on connect, trial for the left click, program rules, settings | `app/src-tauri/src/peripherals.rs` |
| Interface | `app/src/buttons`, `app/src/identity`; demo in `app/src/dev/demoPeripherals.ts` |
| Protocol, evidence per model, sources | `research/devices/razer-remapping.md` |

After changing the registry: `cargo run -p ps-remap --example models_json > app/src/dev/mice.generated.json`, then `python tools/devices/razer_buttons_doc.py`.

Demo without hardware: `vite app`, then `/?demo=naga`, `&plate=two|six|twelve`, `&ask` or `&ask=2` for the link question, `/?demo=db:<model id>` for another mouse.

## Decisions

- Assignments go to the mouse's working copy (slot 0), which unplugging undoes, and are applied again on connect. "Store in the mouse" is a separate choice.
- What a profile does not mention stays as it was found, not as the factory made it.
- The same model is only ever a question. A matching serial number is proof; differing receiver and mouse numbers are not proof of two devices.
- No software fallback for mice without on-board assignment: see the protocol document.

## Known limits

- Bluetooth: no known way to configure these mice. Settings wait for the cable or receiver.
- Two units of the same model keep separate buttons and settings but share lighting profiles and calibration, which are stored per model.
- The order of the buttons on the six-button plate is not confirmed.
- Macros, lift-off calibration and creating on-board slots are not implemented: their formats are not confirmed.
- Windows container ids are not used to match connections: a cable and a receiver are different containers.
- Only Razer mice have button assignment. Identity and connections work for every recognised device.

## First test on the owner's Naga Pro

Only after the owner says they have finished gaming.

1. Quit Synapse and the installed Peripheral Studio from their tray icons. Both would hold the mouse, and only one copy of Peripheral Studio runs at a time.
2. Copy the folder `%APPDATA%\PeripheralStudio` somewhere safe. The test build uses the same folder.
3. Connect the mouse with the cable and start `build\remapping-testing\peripheral-studio.exe` in this worktree.
4. Check that the lighting is as before, then open the mouse and **Customize**. The page reads the assignments; nothing is written.
5. Compare the plate shown under "Side plate buttons" with the fitted one. Swap plates and wait up to ten seconds each time. If it is wrong, choose the plate by hand and note what was shown.
6. Assign side button 1 to **Volume up**, Apply, press it. Then Reset this button, Apply, press it again.
7. Try one of each: a combination (Ctrl + C), wheel tilt, a sensitivity button, the second layer, a program, Disabled. Check that the keyboard's own number keys are unchanged.
8. On the six-button plate, note which physical button reacts to each number.
9. Move the left click to another button and do not answer: it must return after 15 seconds. Then use **Restore mouse buttons** in the tray menu.
10. Unplug and replug: the mouse has its own assignments until the app applies the profile again.
11. Remove the cable and use the receiver. Either the card stays the same, or the question appears: answer Yes. The assignments must still work.
12. Plug the cable in while the receiver stays: still one card. Pair over Bluetooth: the question appears once, and the buttons page explains that it needs the cable or receiver.
13. Performance and Power: change one value, Apply, reopen the page. Set a different polling rate for the receiver only and switch.
14. Last, **Store assignments in the mouse**: turn on, quit the app, replug, test; then turn it off again.

If anything goes wrong: unplug the mouse for ten seconds (switch it off if it runs on the receiver). That discards everything except step 14. Synapse can restore its own assignments at any time.
