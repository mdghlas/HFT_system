# tui — the monitor (not yet written)

`hft-tui`: ratatui + crossterm, a **separate process** that connects to the bot's Unix socket and renders
its lossy event stream. If it is closed, crashes, or is never started, the bot notices nothing. Panels are
listed in `../docs/ARCHITECTURE.md` §9. Attach on the VPS inside tmux.
