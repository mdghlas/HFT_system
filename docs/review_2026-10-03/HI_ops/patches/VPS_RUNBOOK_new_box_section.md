<!-- Proposed replacement for deploy/VPS_RUNBOOK.md §0 header and §11 (review 2026-10-03, HI_ops). The current
§0-§9 describe the netcup trial box (hft-vps, the swept key SWATm6…, config.live/probe) and §11 says the isolated
core is "done" — it was done on that box only. Insert as the new §1 and move the trial text under "History". -->

## 1. The new box — TeraSwitch Frankfurt (AS20326), EPYC 9474F, 48 cores / 96 threads, 384 GB, 2 x 3.84 TB NVMe

Hourly billing: releasing the box deletes its disk and the hot key on it. Nothing below spends SOL or credits.

### 1.1 User, tree and the directories systemd needs before the first start
```
sudo adduser --disabled-password hft
sudo usermod -aG systemd-journal hft          # the cron guard and watch_live.sh read the bot's journal
# the tree at /home/hft/HFT_system, the scorer at /home/hft/HFT_system/scorer (PROJECT_MAP §6 step 2)
sudo -u hft mkdir -p /home/hft/HFT_system/bot/out_burst /home/hft/HFT_system/bot/logs_burst \
    /home/hft/HFT_system/scorer/logs_v1 /home/hft/HFT_system/scorer/out_v1/rows /home/hft/HFT_system/scorer/prices \
    /home/hft/.config/hft/keys
```
Why: `bot/out*`, `bot/logs*`, `scorer/logs_v1`, `scorer/out_v1`, `scorer/prices` are gitignored, so a fresh clone has
none of them. `hft-leader-regions.service` lists `bot/out_burst` and `bot/logs_burst` in `ReadWritePaths=` (an absent
path fails the unit with 226/NAMESPACE) and appends its stdout to `bot/logs_burst/…` (209/STDOUT when the directory is
absent); `hft-scorer.service` appends to `scorer/logs_v1/scorer.stdout.log` (209/STDOUT).

### 1.2 The isolated cores
Find the hot core's SMT sibling first; on Linux/EPYC it is usually `core + 48`, but read it:
```
cat /sys/devices/system/cpu/cpu7/topology/thread_siblings_list      # e.g. "7,55"
lscpu -e | head -20; cat /sys/devices/system/cpu/smt/active
```
Kernel line (`/etc/default/grub`, `GRUB_CMDLINE_LINUX_DEFAULT`), with 7 = `ops.hot_core` and 55 its sibling:
```
isolcpus=managed_irq,domain,7,55 nohz_full=7,55 rcu_nocbs=7,55 irqaffinity=0-5,48-53
```
then `sudo update-grub && sudo reboot`, and check `cat /proc/cmdline`, `cat /sys/devices/system/cpu/isolated` (must
print `7,55`), `cat /sys/devices/system/cpu/nohz_full`. The sibling is isolated and left idle: the hot thread SPINS
(`IdleWait::Spin`, main.rs:958) and a busy sibling would share its core's pipeline and caches. If the raw shred seat is
ever bought with `busy_spin: true`, isolate `streams.shreds.core` (6) and its sibling (54) the same way.
IRQs: `irqaffinity=` keeps new IRQs off the isolated cores; also stop irqbalance from moving them back
(`IRQBALANCE_BANNED_CPULIST=6-7,54-55` in `/etc/default/irqbalance`, then `sudo systemctl restart irqbalance`), and
check `grep -E 'CPU7|CPU55' /proc/interrupts` stays flat during a run.
The bot cannot tell whether its core is isolated (`ops.require_pinning` only proves `sched_setaffinity` succeeded):
read `/sys/devices/system/cpu/isolated` before every run until the bot checks it itself.

### 1.3 Frequency, time, sysctl
```
sudo apt install -y linux-tools-common linux-tools-$(uname -r) chrony
sudo cpupower frequency-set -g performance           # and make it persistent (cpufrequtils or a oneshot unit)
sudo cpupower idle-set -D 10                         # no deep C-states: the relay and stream threads sleep and wake per frame
chronyc tracking                                     # 'System time' offset under ~1 ms; the Helius timing pairs state it
```
Receive buffers — only for the raw shred seat (runbook §13 B.2): `net.core.rmem_max=134217728` covers the 64 MiB
`streams.shreds.rcvbuf_bytes` the bot asks for (it uses SO_RCVBUF, capped at rmem_max; the unit has no CAP_NET_ADMIN).
The decoded-shred feed, pre-confirmations and LaserStream are TCP and need nothing.

### 1.4 Disk and logs
Frames ~1.85 GB/h (NEXT_SESSION item 9) with `record_keep` 400 files per stream (hourly files) is up to ~16 days of
frames, ~0.75 TB — inside one 3.84 TB disk; sync every run off the box (it is deleted on release). The scorer's
`scorer.stdout.log`, `bot/guard.log` and `bot/guard.heartbeat` (the last is trimmed) grow without bound: add
`/etc/logrotate.d/hft` with `copytruncate` for `/home/hft/HFT_system/scorer/logs_v1/*.log` and
`/home/hft/HFT_system/bot/guard.log`. journald holds the bot's stderr: `SystemMaxUse=20G` in `/etc/systemd/journald.conf`.

### 1.5 Units — what a reboot does
- `hft-bot.service` is never enabled and (after the review's patch) has no `[Install]`: a reboot starts no run.
- `hft-scorer.service` and `hft-prices.service`: `enable` them only when the scorer is meant to run all the time
  (CLAUDE.md §8 A); with `enable`, a reboot restarts them and the scorer resumes from its checkpoint.
- `hft-leader-regions.timer`: enabled; runs 2 min after boot and daily.
- A live run that crashes is NOT restarted (Restart=no) and its open positions wait for the next start, which re-arms
  their sells; the cron guard (check 4) notifies while the unit is down with a live position in the book.

### 1.6 The guard
`deploy/scripts/guard.sh` (the review's version) reads the hot key and out dirs from `GUARD_CONFIGS` in `bot/.guard.env`;
arm it with `deploy/scripts/guard.sh --arm` at the start of the Pro window, then
`(crontab -l; echo '* * * * * $HOME/HFT_system/deploy/scripts/guard.sh') | crontab -`.
