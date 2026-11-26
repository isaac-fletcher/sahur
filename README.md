# sahur — Tung Tung Tung Sahur desktop worm

An "Italian brainrot" desktop buddy for the scrim range: a wooden-log character
that walks the taskbar, reacts to pokes/grabs, drums, and **cannot be removed
by killing processes** — it lives as a *worm* injected into existing host
processes. Exactly ONE Sahur is ever visible; kill its host and a survivor
takes over within ~10s, the sweep re-injects, and the character migrates.

## Architecture

```mermaid
flowchart LR
    D["rundll32 sahur.dll,DeploySystem<br/>(SahurStart task, SYSTEM)"] -->|"CreateRemoteThread<br/>LoadLibraryA"| H1["members = every<br/>non-critical process<br/>(explorer, taskhostw, …)"]
    H1 -->|"DllMain self-start<br/>member_boot"| L["swarm join<br/>per-session mutex"]
    L --> M{"Global\SahurMaster4_sN<br/>mutex race"}
    M -->|"winner"| B["run_buddy(): staged rollout<br/>of 12 characters + bgm"]
    M -->|"losers"| S["WaitForSingleObject<br/>(10s poll kill file)"]
    S -->|"WAIT_ABANDONED<br/>(master died)"| T["takeover + run_buddy()"]
```

- **Workspace crates**
  - `sahur-dll` — the payload cdylib (`C:\Windows\Temp\sahur.dll`); exports
    `SahurStart` (manual member boot), `DeploySystem` (task entry: heal
    winrm, clear kill file, `inject_all`) and `Deploy` (manual in-session
    deploy), all rundll32-callable.
  - `.` (root) — the `sahur` lib (buddy engine, injection, swarm) + thin exe
    for manual mode dispatch.
- **No process spawns.** Members are created purely by remote-thread
  `LoadLibraryA` injection into existing processes (the `NO_INJECT` list
  excludes anything destabilizing). The deployer never appears as a window
  or a visible process of its own.
- **Members unload on exit** (`FreeLibraryAndExitThread`): a kill-file
  drain leaves hosts CLEAN, so a later `inject_all()` re-runs DllMain and
  the fresh DLL image — redeploys do not need hosts to recycle. Verified:
  the same pids re-attach after a kill/trigger cycle.
- **Single visible instance per session**: `Global\SahurMaster4_sN` mutex
  election; the winner runs the buddy, losers sleep-poll. Master death =
  abandoned mutex = first waiter takes over; the 5-min sweep re-grows the
  pool, so killing members one by one is whack-a-mole.
- **Kill switch**: `--stop` writes `C:\ProgramData\sahur.die`. Every member
  exits (and unloads) when it sees the file. **Nobody deletes it** (a member
  that deletes it would hide the signal from the rest — TOCTOU);
  `--deploy`/`--deploy-system` clear it as the reset point.
- **Deploy guard**: per-session `Global\SahurSwarm4_sN` mutex + the
  `NO_INJECT`/`host_is_rundll32` guards make re-triggering harmless.

## Framework: adding characters, memes, activities

All content lives in tables in `src/registry.rs`, so new content does not
touch the behavior engine:

- **Character** = one `Kind` variant + one `CHARACTERS` row: window class,
  sprite blob + dims (160 px-tall premultiplied BGRA under
  `assets/sprites/`), greeting, poke lines, note lines, voice
  (pitch/volume), walk speed, `flies`/`bombs`, rollout slot
  (`First`/`Second`/`Third`/`Shuffled`), and the `gags` list of activities
  it may fire. Table order must match the enum variant order (`kind as
  usize` indexes it).
- **Meme** = one `MEMES` row: name, blob, dims. `ShowPicture` picks from
  the table at random.
- **Activity** = one `Gag` variant + one `fire_gag` arm in `src/lib.rs`
  (the only place gags are dispatched) + the variant added to the
  `gags` lists of the characters allowed to do it.

Sprite dims must match the generated blobs exactly (invariant #7).


## Modes

| entry | runs where | effect |
|---|---|---|
| `sahur.exe` | anywhere | join swarm (race for master) |
| `rundll32 sahur.dll,Deploy` | interactive session | clear kill file + inject everything once |
| `rundll32 sahur.dll,DeploySystem` (SahurStart task, SYSTEM, at logon) | session 0 | heal winrm, clear kill file, `inject_all` |
| `sahur.exe --stop` | anywhere | write kill file, whole swarm exits ≤10s |


## Hard-won invariants (do not regress)

1. **Member threads spawned from DllMain must not touch Rust std
   immediately.** A thread created during loader-init can run before
   static-TLS arrays are patched; the first `#[thread_local]` access
   faults. Remote-injected loads are safe — the host is a
   fully-initialized process — and `member_boot` still sleeps past the
   loader lock before touching std.
2. **A DLL mapped into other processes cannot be overwritten — but it can
   be renamed.** Once injected everywhere, `Copy-Item` onto
   `C:\Windows\Temp\sahur.dll` fails silently; park the old copy first
   (e.g. rename it to `sahur.oldN.dll`). Members UNLOAD on kill-file
   exit, so the next deploy's `inject_all()` loads the fresh image into
   the same hosts.
3. **Unload before exit, or redeploys silently die.** Members exit via
   `FreeLibraryAndExitThread`; without it a drained host keeps the DLL
   mapped with `JOINED=true` forever — `LoadLibraryA` then only
   refcounts, DllMain never runs again, and the session never revives
   without recycling its processes. The sweep thread and `inject_all`
   must therefore observe the kill file at 1 s granularity, or they
   fault inside the unmapping image.
4. **`DIB` is the HBITMAP handle, not the pixel buffer.** The buffer is the
   separate `CreateDIBSection` out-param, kept in `DIB_BITS`. Memsetting
   `DIB as *mut u32` memsets through a handle → immediate VCRUNTIME140
   (`memset+0x60`) crash; the replenishment loop turns this into a
   master-crash storm.
5. **The render DIB is shared by all buddy windows** — `frame()` clears it
   every frame or each window presents the composite of all characters
   drawn before it (looks like stacked/overlapping spawns).
6. Sprite blobs must be **premultiplied BGRA** — GDI+ `PixelFormat32bppPARGB`
   scan0 memory is B,G,R,A. PIL's RGBA order renders red/blue swapped
   (wood-brown log appears blue).
7. The dims in `Kind::sprite()` must match the generated `.rgba` blobs
   exactly; a wrong width/stride renders as horizontal smear streaks.
8. Characters spawn into home lanes ((kind+0.5)/12 of screen width) and 70%
   of walks head homeward — otherwise the random walk clusters them into
   one spot.
9. **Member threads must `CloseHandle` their swarm/master mutexes on every
    exit path.** Injected hosts (explorer, taskhostw, …) outlive their
    member thread; a leaked handle keeps the named-mutex object alive
    forever, so a later `--deploy` sees "swarm already running" and no-ops.
    (Mutex names are versioned `…4` precisely to escape one such
    stale-handle lockout without a reboot.)
10. **Never run `inject_all()` on the UI thread.** Each target can block
    `WaitForSingleObject` for seconds; the master's frame loop froze the
    moment its first on-frame sweep fired. The periodic sweep runs on a
    dedicated background thread (`start_sweep_thread` from `run_buddy`).
11. **rundll32 hosts must not self-start members from DllMain** — the
    loader exits when the export returns, so a transient member winning
    mastership would churn. `host_is_rundll32()` guards this, and
    `rundll32.exe` is on `NO_INJECT`.
12. **Arrays filled from embedded blob tables must be sized from the table.**
    `PICS` was a fixed `[_; 6]` while the meme table grew to 11 — the render
    loop's `PICS[i] = bmp` indexed out of bounds, panicking with
    `panic=abort` (0xc0000409) inside EVERY master right after `bgm: start`,
    causing a silent takeover-cascade crash storm. It is now
    `[_; MEMES.len()]`. Same rule for any new blob-driven array.
13. **Never hammer MCI retries.** Retrying `mciSendStringW` open/close
    against a wedged RDP audio endpoint more often than every ~30 s wedged
    the whole RDP connection — the desktop went black and input stopped
    while the swarm kept running. The `audio_health` heal therefore backs
    off 30 s → 2 min → 5 min after failures.

## Building

```
cargo build --release                               # exe (manual ops)
cargo build --release -p sahur-dll                  # payload DLL
cargo build --release --no-default-features         # exe, silent (no sahur.log)
cargo build --release -p sahur-dll --no-default-features  # payload DLL, silent
```

The `debug` feature (on by default) enables the `dlog()` telemetry log at
`C:\Windows\Temp\sahur.log`; build with `--no-default-features` for a
payload that writes no log.

## Deploying

1. Copy `target/release/sahur_dll.dll` to `C:\Windows\Temp\sahur.dll`.
   If a swarm is already running, rename the mapped copy to
   `sahur.oldN.dll` first (invariant #2).
2. Register a `SahurStart` logon task (SYSTEM, at logon) running
   `rundll32 C:\Windows\Temp\sahur.dll,DeploySystem` and trigger it, or
   run `rundll32 C:\Windows\Temp\sahur.dll,Deploy` in the interactive
   session.

Stop with `sahur.exe --stop` (members exit AND unload).

## Process injection (the only residency)

The swarm lives inside **every non-critical process** on the box:

- `inject_all()` (called by `DeploySystem`/`Deploy` and every ~5 min by the
  master's sweep thread) walks a `CreateToolhelp32Snapshot` of all
  processes and injects `C:\Windows\Temp\sahur.dll` into each:
  `OpenProcess` → `VirtualAllocEx` path buffer →
  `CreateRemoteThread(LoadLibraryA)` (kernel32 shares one boot-time ASLR
  base in every process, so the address is valid remotely). We hold
  SeDebugPrivilege (SYSTEM task / admin), so cross-session injection
  works without spawning anything.
- The remote thread's DllMain self-starts a member thread (`member_boot`):
  sleeps past the loader lock, joins once (`JOINED` guard is per-process
  DLL data), then `run_swarm_eligible(session_is_active())`.
- **Per-session swarms**: members in ANY logged-on, ACTIVE session are
  full members; the master/swarm mutexes are session-scoped
  (`Global\SahurMaster4_s<sid>` / `SahurSwarm4_s<sid>`), so each
  interactive session elects its own master and renders its own
  characters and music. Members in session 0 or disconnected sessions
  stay **dormant** — and PROMOTE themselves as soon as
  `session_is_active()` turns true (a reconnect revives them).
- **New/reconnected sessions auto-populate** (≤5 min): the master's sweep
  re-injects AND **seeds** — any WTSActive session without a live
  `SahurSwarm4_s<sid>` mutex gets `inject_session(sid)` (its existing
  processes injected cross-session), which join and elect their own
  master.
- Skipped: `NO_INJECT` blocklist (`lsass`, `csrss`, `smss`, `wininit`,
  `winlogon`, `services`, `svchost`, `dwm`, `logonui`, `conhost`,
  `audiodg`, `fontdrvhost`, `sihost`, `wsmprovhost` — the WinRM ops
  channel — `rundll32.exe` — our loader hosts — and `sahur.exe` itself),
  WoW64 (32-bit) processes, and any process `OpenProcess` refuses
  (protected). `LoadLibraryA` failures return a null HMODULE and are
  skipped.
- `--stop` (kill file) stops all member threads AND unloads the DLL from
  every host (`FreeLibraryAndExitThread`, invariant #3) — full cleanup
  with no process restarts.

### The meme-picture gag

`ShowPicture` (goose gag 2): spawns a 240×180 layered `SahurPic` window —
paper mat + a REAL meme from the `MEMES` table (11 entries, fetched from
imgflip, embedded premultiplied-BGRA), slides in from a screen edge
(smoothstep, 1.4s) and then **STAYS until clicked — no timed disappear**.
Drawn once into the shared DIB, animated purely by `SetWindowPos` from
`tick_pictures` — no per-frame redraw.

## Characters

Twelve characters, one window each, all hosted by the session master's
thread (the `CHARACTERS` table, App stored in each window's `GWLP_USERDATA`):

| character | sprite | voice | lines |
|---|---|---|---|
| Tung Tung Tung Sahur | `assets/sprites/sahur.rgba` | bedug drum | "SAHUR!!"… |
| Ballerina Cappuccina | `assets/sprites/cappuccina.rgba` | music-box plink (2.4×) | "pirouette~"… |
| Tralalero Tralala | `assets/sprites/tralalero.rgba` | low shark hum (0.55×) | "HAI HAI HAI"… |
| Bombardillo Crocodillo | `assets/sprites/bombardillo.rgba` | propeller buzz (1.6×) | "BOMBARDILOOO"… |
| Brr Brr Patapim | `assets/sprites/brr_brr_patapim.rgba` | creaky tree | "BRR BRR"… |
| Cappuccino Assassino | `assets/sprites/cappuccino_assassino.rgba` | shuriken ting | "…" |
| Boneca Ambalabu | `assets/sprites/boneca_ambalabu.rgba` | rubber thump | "ribbit"… |
| Bombombini Gusini | `assets/sprites/bombombini_gusini.rgba` | goose honk | "HONK"… |
| Frigo Camelo | `assets/sprites/frigo_camelo.rgba` | fridge hum | "brrr…" |
| La Vaca Saturno | `assets/sprites/la_vaca_saturno_saturnita.rgba` | low moo | "moo"… |
| Trippi Troppi | `assets/sprites/trippi_troppi.rgba` | bubbly squeak | "trippi!"… |
| Chimpanzini Bananini | `assets/sprites/chimpanzini_bananini.rgba` | jungle boing | "oo oo aa"… |

**Staged rollout**: one character exists at master start; one more every
`ROLLOUT_SECS` (120 s) from the first character's frame timer (`rollout: N
up` in the log). Order comes from each character's `rollout` slot: Sahur
ALWAYS first, Cappuccina ALWAYS second, Bombardillo ALWAYS third, the other
nine shuffled per run. Home lanes are `(kind+0.5)/12`. The `flies`/`bombs`
fields gate cruising altitude + bombing (**Gusini flies and bombs exactly
like Bombardillo**), and the per-character `gags` list decides which
activities each one fires.

Sprites are real meme images fetched from pngall/pngmart/mercharts,
preprocessed to 160px-tall **premultiplied BGRA** and embedded via
`include_bytes!`; the build does no image decoding. They render through the
existing world transform (squash/tilt/flip via `GdipDrawImageRectRectI`), so
state-machine gags still work.

Behavior engine: state machine
(Idle/Walk/Poke/Grab/Fall/Landed/Solo/Stare/Escalate/Bonk/Runaway/Flip/Sleep/
Bombing/Dash), autonomous wandering (random direction + duration — the
characters do NOT track the mouse; dragging requires holding the left
button), drag-with-velocity throw, right-click menu, bother-counter
escalation, speech bubbles as the primary non-audio channel (RDP often
carries no audio). Characters keep home lanes ((kind+0.5)/12, 70% of walks
head homeward) so they stay spread out.

## Audio

**Background music**: "ITALIAN BRAINROT MUSICAL" (DJ Tralalero Tralala,
128 kbps MP3, ~1.2 MB, `assets/bgm.mp3`, embedded via
`include_bytes!`) plays on repeat for the life of each session's master:
written once to `C:\ProgramData\sahur_bgm.mp3`, played through MCI
(`mciSendStringW`, `type mpegvideo`, `play sahurbgm repeat`; the alias is
per-process, so each session's master gets its own player on that
session's audio channel). `bgm: start open=0 play=0` in the log confirms
both MCI calls succeeded.

**SFX**: everything except two events was removed — the only remaining
synth sounds are the bomb **detonation** boom and the Dash/Runaway
**running** squeaks. No footsteps, voice lines, pokes, landings, whistles.

**Music self-heal**: `audio_health()` (every 5 s) re-opens the music when
MCI stops reporting "playing" or the waveOut device dies (a failed
`waveOutWrite` nulls `WAVE_OUT` — the surest sign the audio stack
restarted), and refreshes the MCI graph every 30 min regardless. Failed
heals back off 30 s → 2 min → 5 min (invariant #13).

## Desktop-Goose interactions

Each character has a **mischief timer** (40–100 s initial, then 60–180 s
re-arm, wall-time countdown) that fires a kind-specific gag from Idle:
Sahur and Cappuccina get the classic goose gags, Tralalero sprints, and
Bombardillo bombs:

- `StealCursor` — walks to the cursor, "grabs" it (`SetCursorPos` rides above
  the character while it wanders), then releases: "you may have it back"
- `DragWindow` — picks a random visible top-level window (`EnumWindows`,
  300–1500 px wide, skipping taskbar/buddies/notes) and slowly shuffles it
  across the screen, edge pinned to the character: "let me help you organize"
- `CarryNote` — spawns a small layered paper-note window (drawn once into
  shared DIB, then only moved), carries it around, and drops it; dropped
  notes live 45 s (or until clicked)
- `Dash` (Tralalero only) — 4–8 s full-screen sprint at ~620 px/s in a random
  direction (any angle, incl. diagonals), bouncing off all four screen
  edges with a stretch/zip effect and rapid sneaker squeaks; ends with a
  tumble (`Fall`) back to the ground: "i am SO fast"
- `Bombing` (Bombardillo only) — cruise-altitude hover, spawns a `SahurBomb`
  layered window carried under the belly for ~2.4 s, then releases it;
  `tick_bombs` accelerates the fall and on impact detonates: boom sound +
  `minimize_all_windows()` (every real top-level window is `SW_MINIMIZE`d;
  buddies/notes/bombs/taskbar/desktop excluded). Clicking a bomb detonates
  it early.
- `Bombing` alt: `confetti drop` (Bombardillo only, 50%) — spins solo while
  `spawn_confetti` bursts 14 click-through 16×16 `SahurConf` windows at its
  position; `tick_confetti` drops them (vy → 250 px/s cap, sine sway), they
  rest 1.8 s on the ground and vanish: "party!!"
- `Conga` — the whole troupe marches the screen perimeter in single file at
  240 px/s (each character offset ~105 px along the path, `conga_drive`
  overrides the state machine while `CONGA_T` runs): "CONGA!!"
- `ErrorDialog` — spawns a 320×150 fake "sahur.exe has stopped working"
  window (red ✕ circle, [no] / [definitely not] buttons; reuses the
  `SahurPic` class so it inherits slide-in-from-edge + click-to-dismiss):
  "uh oh"
- `Chase` (`State::Chase`) — the character trots after the live cursor
  (`GetCursorPos`, walk speed ×1.7) until within 70 px, then loses interest:
  "follow me!!"
- `Poke riot` — third poke on one character now has a 50% chance to set
  `RIOT_T = 24 s`: everyone scatters off-screen at 430 px/s, then sneaks
  home crouched (sy 0.88) at 95 px/s: "MOB!!". (Other 50%: `Escalate` as
  before.)

All on the swarm master's single UI thread; the shared GDI objects stay
 safe because every window's frame presents sequentially.
