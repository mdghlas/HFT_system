# Starting the day-5 study session

Two parts: what you do at the keyboard, then the one line you paste into Claude.

## Part 1 — what you do

**1. Wait for the automatic stop to finish.** It fires at 17:52 UTC and usually finishes 30–45 minutes
later. Check with:

    tail -f ~/study_archive/day5_stop.log                    # Ctrl-C only stops the viewing
    cat ~/study_archive/day5_2026-09-16/STOP_REPORT.md

It must say **Problems: 0** and **Integrity verdict: PASS**.

**2. Close VS Code completely** (File → Exit, every window). Safe at any time: the scorer, the automatic
stop, and the target-wallet poller all run on their own.

**3. Open Windows Terminal → Ubuntu**, and check VS Code's background server has gone:

    pgrep -fc vscode-server       # should reach 0 within a few minutes
    pkill -f .vscode-server       # only if it is still above 0 after 5 minutes, with VS Code closed

**4. Start Claude inside tmux, in exactly this folder:**

    tmux new -s study
    cd ~/HFT_system
    claude --model claude-fable-5-1 --add-dir ~/pump_scorer --add-dir ~/study_archive --add-dir ~/target_wallet_live

Start it in `~/HFT_system` itself, not a subfolder: that is where the project's memory and its
`CLAUDE.md` are loaded from (the saved rules were copied to that path on 2026-09-16). The `--add-dir` flags let it read the archive and the scorer without asking
every time. Type `/model` once inside to confirm Fable 5.1.

**5. Leaving and coming back.** Detach with `Ctrl-b` then `d`; the study keeps running. Come back with
`tmux attach -t study`. Keep the laptop plugged in.

## Part 2 — paste this

The full start prompt — the study, then every phase after it in order — is
**`HFT_system/docs/START_PROMPT.md`**. Paste its code block as the first message.

## Opening it in VS Code instead

Fine now that the recording is over (the memory objection was about protecting the scorer). From an
Ubuntu terminal: `code ~/HFT_system` (or File → Open Folder → `\\wsl$\Ubuntu\home\mdghlas\HFT_system`).
Open the Claude Code panel, `/model` → Fable 5.1, paste the prompt. The data folders are links to places
outside the workspace (`~/study_archive`, `~/pump_scorer`, `~/target_wallet_live`): allow the reads when
asked, or run `/add-dir ~/study_archive` and the other two once. Keep one VS Code window, one heavy job
at a time, and the laptop plugged in.
