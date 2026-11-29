<!-- Generated from cheatsheets/*.md by scripts/build-cheatsheet.py: edit those, then run it. -->
# cheatsheet

Everything wired up by this repo, grouped by tool. One app at a time: the files in [cheatsheets/](cheatsheets/), `cheat <app>` in a terminal (`cheat <words>` searches every app), `:Cheat` in Neovim, `prefix ?` in tmux.

[dotfiles](#dotfiles-install--update) · [shell](#shell-zsh) · [tmux](#tmux) · [neovim](#neovim-leader--space) · [learn](#learn--train-all-offline) · [tamp](#music-tamp) · [kitty](#kitty) · [git](#git) · [claude](#claude-code) · [codex](#codex)

## dotfiles (install & update)

| cmd | does |
|---|---|
| `./install.sh` | everything for this OS (macOS, Arch, Debian/Ubuntu, Fedora/RHEL); no root needed on Linux |
| `./install.sh --profile cli` | shell, tmux, nvim and CLI tools only (minimal boxes) |
| `./install.sh --list-steps` · `--only <step>` · `--skip <step>` | show steps · re-run one · skip one |
| `./install.sh --link-only` · `--dry-run` | just symlinks · print the plan |
| `$DOTFILES/learn/fetch.sh` | refresh exercises, projects and offline docs before a flight |
| `dotfiles status` · `dotfiles update` | what's installed and whether a newer release exists · update: a release install switches versions, a clone does `git pull --ff-only`; both re-run the installer with your flags |
| `dotfiles rollback` · `dotfiles list` | back to the previous release (again: forward) · the versions on disk (last 3 kept) |
| `DOTFILES_NO_UPDATE_CHECK=1` | in `~/.zshrc.local`: never ask `Update now? [y/N]` (asked once per release, checked daily in the background) |

---

## shell (zsh)

![tools: every installed CLI tool, grouped, with a tldr preview](docs/img/tools.png)

### navigation
| keys | does |
|---|---|
| `cd <partial>` / `cdi` | zoxide-powered cd: real paths as usual, else jump to the best-ranked match / pick interactively (`z` / `zi` also work) |
| `1` … `5` | `cd ..`, `cd ../..`, … up N levels |
| `mkcd <dir>` | mkdir + cd |
| `Ctrl-T` | fzf **file picker** — insert path at cursor |
| `Ctrl-R` | atuin **history search**: every shell's history, fuzzy ([below](#history-files-processes-atuin-yazi-btop-direnv)) |
| `↑` / `↓` | history entries starting with what you've typed |
| `Alt-C` | fzf **cd** into a subdirectory |
| `Alt-Y` | copy current command line to clipboard via OSC52 (no execute; works over SSH/tmux) |
| `Shift-Tab` | accept autosuggestion |
| `Alt-←/→` or `Shift-←/→` | word back / forward (stops at `/` and `.`) |
| `Alt-Backspace` / `Alt-Delete` / `Shift-Backspace` | delete previous word |
| `Home` / `End` / `Delete` | work in every mode (normal, app, legacy sequences) |
| ` cmd` (leading space) | run without saving to history |

### discover what you have
| keys / cmd | does |
|---|---|
| `cheat <app>` · `cheat <words>` | one app's keys (`cheat tmux`, `cheat nvim`) · every key that mentions them, in any app (`cheat split`, `cheat tmux session`); `cheat` alone searches them all as you type |
| `Tab` | fuzzy completion menu for any command, flag, file, `learn` exercise or `play` game; type to filter, `<` / `>` switch groups |
| `rg --<Tab>` · `learn <Tab>` · `learn start <Tab>` | e.g. search every rg flag · every course · every exercise with its title |
| `r<Tab>` | commands starting with r, each previewed with its tldr examples |
| `tools` | every CLI tool installed here, grouped, with a live tldr preview (`tools rg` for one) |
| `tldr <cmd>` / `man <cmd>` | examples first / the full manual |

### listing (eza)
| cmd | does |
|---|---|
| `ls` | icons, dirs first |
| `ll` | long listing |
| `lrt` | long listing, newest last |
| `lt` | tree, 2 levels |

### aliases & functions
| cmd | does |
|---|---|
| `cat` | `bat --paging=never` |
| `vim` / `vi` | `nvim` |
| `lg` | lazygit |
| `rm` | `trash` (macOS) / `trash-put` (Linux) |
| `img <file>` | show image inline (kitty icat) |
| `c` | clear |
| `mux` | attach or create tmux session `main` |

### history, files, processes (atuin, yazi, btop, direnv)
| keys / cmd | does |
|---|---|
| `Ctrl-R` | atuin: search the history of every shell, fuzzy. `Enter` or `Tab` puts the command on the line, `Ctrl-R` again cycles the filter (global, host, session, directory, …), `Esc` leaves. Local only: no account, no sync |
| `atuin stats` · `atuin search <text>` | your most-used commands · search without the UI |
| `y [dir]` | yazi file manager; quit with `q` and the shell is in the directory you were in (`Q` quits without moving) |
| in yazi | `h j k l` move · `Enter` open · `Space` select · `y` `x` `p` copy / cut / paste · `d` trash (`D` delete) · `a` new (`name/` makes a dir) · `r` rename · `.` hidden files · `s` / `S` search names / contents · `z` fzf jump · `Z` zoxide jump · `~` help |
| `btop` | CPU, memory, disks, network and processes, graphed (`f` filter, `k` kill, `Esc` menu, `q` quit) |
| `direnv allow` | trust this directory's `.envrc`: its variables load when you `cd` in and unload when you leave (the prompt shows it) · `direnv edit .` · `direnv deny` |
| `ssh <host>` | in kitty (outside tmux) this is `kitten ssh`, which brings kitty's terminfo and shell integration along; plain `ssh` everywhere else |

Images preview in yazi inside tmux too (kitty graphics, passed through by tmux).

### scripts (`bin/` → `~/bin`)
| cmd | does |
|---|---|
| `cmd \| copy` | stream output **and** copy it (OSC52 locally, over SSH and in tmux; plus pbcopy / wl-copy / xclip when local) |
| `copy -n` | same, keep trailing newline |
| `copy_cmd echo hi` | copy the text `echo hi` without running it |
| `test_colors.sh` | 16 / 256 / truecolor + style test |
| `test_text_styles.sh` | bold / italic / underline test |

### secrets & machine-local config
`~/.zshrc.local` is sourced at the end if it exists and is **not tracked**. Put API keys and machine-specific paths there.

---

## tmux

**prefix = `Ctrl-a`** (also `Ctrl-b`). `prefix + ?` for the popup, `cheat tmux` for this page in a shell.

### no prefix
| keys | does |
|---|---|
| `Ctrl-h/j/k/l` | navigate panes (vim-aware — passes through to nvim splits and Claude's split in nvim) |
| `Alt-h` / `Alt-l` | previous / next **window** |
| `Alt-j` / `Alt-k` | previous / next **session** |
| `Alt-1` … `Alt-0` | jump to window 1–10 |
| `Alt-H/J/K/L` (shift) | resize pane |
| `Alt-←/→` | passed through to the shell (word movement) |

### windows
| keys | does |
|---|---|
| `prefix c` | new window (inherits cwd) |
| `prefix ,` | rename window |
| `prefix .` | move window to index |
| `prefix <` / `>` | swap window left / right |
| `prefix Tab` | last window |
| `prefix X` | kill window (confirms) |

### panes
| keys | does |
|---|---|
| `prefix "` or `-` | split stacked (top/bottom) |
| `prefix %` or `_` | split side-by-side (left/right) |
| `prefix z` | zoom toggle |
| `prefix Space` | cycle layouts (side by side, stacked, one big pane plus the rest, tiled) |
| `prefix {` / `}` · `prefix Ctrl-o` | swap this pane with the previous / next · rotate every pane one place |
| `prefix =` / `\|` | balance horizontally / vertically |
| `prefix q` | show pane numbers |
| `prefix x` | kill pane (confirms) |

### sessions
| keys | does |
|---|---|
| `prefix T` | **sesh**: fuzzy-pick a tmux session or a zoxide directory (with preview) and switch to it, creating the session if needed. In the picker: `^a` all · `^t` sessions · `^g` configured · `^x` zoxide dirs · `^f` find dirs · `^d` kill session |
| `prefix s` | session picker |
| `prefix F` | fzf picker over sessions / windows / panes |
| `prefix C-c` | new session |
| `prefix C` | new session, prompt for name |
| `prefix g` | goto session (prompt with completion) |
| `prefix C-f` | find session by name |
| `prefix A` | alternate (last) session |
| `prefix $` | rename session |
| `prefix @` / `t` | promote pane to session / join pane from session |
| `prefix C-x` | kill session (confirms) |
| `prefix d` | detach |

### copy mode (vi)
| keys | does |
|---|---|
| `prefix [` | enter copy mode (mouse wheel also enters it) |
| `v` / `C-v` | begin selection / rectangle toggle |
| `y` | copy + exit |
| `Esc` | cancel |

### toggles & misc
| keys | does |
|---|---|
| `prefix m` | toggle mouse |
| `prefix S` | synchronize panes (type in all at once) |
| `prefix C-l` | clear screen + scrollback |
| `prefix r` | reload config |
| `prefix I` | install plugins (tpm; the installer already cloned them at the commits in `pins.txt`) |
| `prefix P` | **focus timer**: a 50-minute block counting down in the status bar (`◔ focus 32m`); again stops it early. When it's up: a message here and a desktop notification (macOS, or Linux with `notify-send`) |

Focus length: `set -g @focus-minutes 25` (in tmux.conf, or `tmux set -g @focus-minutes 25` for now), or `FOCUS_MINUTES=25` in the environment tmux starts with. The timer is `~/.tmux/scripts/focus.sh` (`start [min]`, `stop`, `toggle`, `status`); its state is one line in `~/.local/state/dotfiles/focus`.

Status bar: session pill (green) · windows (active = pink pill; ● activity, 🔔 bell, 🔍 zoom) · right: PREFIX / COPY / SYNC, focus timer (while one runs), host (SSH only), now playing, weather (hidden offline), date + time pill. Active pane border: purple in copy mode, orange while synced.

Renames (`,` `$`), move (`.`), find (`C-f`) and new/goto session (`C` / `g`) open a small centred popup with the current name pre-filled: Enter applies, Esc cancels. Kills (`x` `X` `C-x`) ask in a Yes/No menu with Cancel pre-selected.

---

## neovim (leader = `Space`)

Press a leader prefix and pause: which-key lists everything under it. `<leader>?` shows buffer-local keys, `<leader>sk` searches every keymap, `<leader>sC` (or `:Cheat`) shows this page in a float (`:Cheat tmux` for another app's).
Layout: `nvim/lua/config/` (options, keymaps) · `nvim/lua/plugins/` (one file per concern) · `nvim/lua/plugins/lang/` (one file per language).

### languages (all offline once installed)
| language | LSP | format | run `<leader>rr` | debug |
|---|---|---|---|---|
| Python | basedpyright + ruff | ruff (on save) | `.venv` python, else python3 | debugpy (`<leader>dm` test method) |
| C / C++ | clangd (Xcode's on macOS) | clang-format (on save if `.clang-format`) | clang or gcc (`<leader>rc`), -std=c23 / c++26 + ASan/UBSan where they work | codelldb ("Debug current file") |
| Swift | sourcekit-lsp | swift-format / SwiftFormat | `swift run` (packages) or `swift file` | lldb-dap · Xcode apps: `<leader>X…` |
| SystemVerilog / Verilog | slang-server | Verible (`<leader>f`) | Verilator `--binary` or Icarus (`<leader>rc`); top = module named after file | waves: `<leader>ro` → surfer |
| Haskell | haskell-language-server | fourmolu (on save) | runghc | |
| Rust | rust-analyzer via rustaceanvim, clippy on save | rustfmt (on save) | `cargo run` in a Cargo project, else `rustc` | codelldb (`<leader>dn` debuggables) |
| Lua / shell | lua_ls + lazydev / bashls + ShellCheck | stylua / shfmt (`<leader>f`) | `nvim -l` / bash | |

Standalone C++ files default to **C++26** and C files to **C23** (`clangd/config.yaml`); projects use their `compile_commands.json`.

### code (LSP)
| keys | does |
|---|---|
| `K` | hover docs |
| `grd` / `grr` / `gri` / `grt` / `grD` | definition / references / implementation / type / declaration |
| `grn` or `<leader>cr` | rename symbol |
| `gra` or `<leader>ca` | code action |
| `gO` / `gW` | document / workspace symbols |
| `]d` `[d` · `]r` `[r` | next/prev diagnostic · next/prev reference to symbol under cursor |
| `<leader>q` / `<leader>Q` | diagnostics list (buffer / workspace) |
| `<leader>cs` | symbols outline |
| `<leader>cl` | run code lens |
| `<leader>ch` | C/C++: switch source ↔ header |
| `<leader>cR` / `<leader>ci` | restart LSP / LSP info |
| `<leader>f` | format buffer |
| `<leader>th` · `<leader>td` · `<leader>tf` | toggle inlay hints · multi-line diagnostics · format on save |

### completion & snippets
| keys | does |
|---|---|
| `Ctrl-y` / `Tab` / `Enter` | accept suggestion (all three work; `Ctrl-e` closes the menu for a plain newline) |
| `Ctrl-n` / `Ctrl-p` | next / previous suggestion |
| `Ctrl-Space` | reopen the menu (it opens by itself as you type; `Ctrl-e` closes it) · with the menu open: show / hide its docs |
| `Tab` / `Shift-Tab` | jump between snippet placeholders |
| `Alt-s` | signature help: the parameters of the call you're typing (it also pops up by itself after `(` and `,`) |

SystemVerilog snippets: `mod` `modp` `aff` `affs` `acomb` `fsm` `intf` `pkg` `struct` `enum` `genfor` `tb` `assertp` `coverp` `cg` `class` `func` `task` `fork` · UVM: `uvm_item` `uvm_seq` `uvm_drv` `uvm_mon` `uvm_agent` `uvm_sb` `uvm_env` `uvm_test` `uvm_top` `uinfo` `uerr` `ufatal` `cfgset` `cfgget`.

### run & build (overseer)
| keys | does |
|---|---|
| `<leader>rr` / `<leader>rR` | run current file / with arguments |
| `<leader>ro` | pick a project task (make, cmake, swift build/test, pytest, verilator lint, iverilog, surfer…) |
| `<leader>rl` | re-run last task |
| `<leader>rc` · `:Toolchain [c\|cpp\|hdl]` | choose what `<leader>rr` uses: clang / gcc / gcc-NN, clang++ / g++, Verilator / Icarus (saved) |
| `<leader>rt` | toggle task list (`o` open output, `dd` dispose) |
| `<leader>rs` | run a shell command as a task |

### debug (nvim-dap)
| keys | does |
|---|---|
| `<leader>db` / `<leader>dB` | toggle breakpoint / conditional breakpoint |
| `<leader>dc` or `F5` | start / continue |
| `<leader>do` `<leader>di` `<leader>dO` (`F10` `F11` `F12`) | step over / into / out |
| `<leader>dC` | run to cursor |
| `<leader>de` | evaluate expression / selection |
| `<leader>du` / `<leader>dr` | toggle debug UI / REPL |
| `<leader>dl` / `<leader>dt` | run last / terminate |

### Xcode projects (macOS)
Run `:XcodebuildSetup` once in the project root (writes `buildServer.json` so sourcekit-lsp understands the `.xcodeproj`).
| keys | does |
|---|---|
| `<leader>XX` | all Xcode actions |
| `<leader>Xr` / `<leader>Xb` / `<leader>Xd` | build & run on simulator / build / build & debug |
| `<leader>Xt` / `<leader>XT` / `<leader>Xe` | tests / test class / test explorer |
| `<leader>Xs` / `<leader>Xp` / `<leader>Xl` | select device / SwiftUI preview / logs |
| `<leader>Xo` | open in Xcode (previews, signing, asset catalogs) |

### SystemVerilog design (slang-server)
| keys | does |
|---|---|
| `<leader>vh` / `<leader>vs` / `<leader>va` | design hierarchy / search hierarchy / select active instance |
Per-project include dirs, file lists and UVM paths go in `.slang/server.json`.

### Rust (rustaceanvim)
| keys | does |
|---|---|
| `<leader>ce` / `<leader>cE` | explain this error (`rustc --explain`) / the full compiler message |
| `<leader>cm` | expand the macro under the cursor |
| `<leader>cD` | open docs.rs for the symbol |
| `<leader>cp` / `<leader>cC` | parent module / open Cargo.toml |
| `<leader>rn` / `<leader>dn` | run / debug a test, binary or example (runnables / debuggables) |
| `<leader>th` | hide / show inlay hints (inferred types and lifetimes, on by default) |
In `Cargo.toml`, crates.nvim shows the latest version of each dependency; `gra` upgrades it.

### search (telescope)
| keys | does |
|---|---|
| `<leader>sf` / `<leader>sg` / `<leader>sw` | files / live grep / word under cursor |
| `<leader><leader>` / `<leader>s.` | open buffers / recent files |
| `<leader>/` / `<leader>s/` | fuzzy in buffer / grep open files |
| `<leader>sh` `sk` `sc` `sd` `sq` `st` | help / keymaps / commands / diagnostics / quickfix / TODOs |
| `<leader>sr` / `<leader>sn` / `<leader>sN` | resume / nvim config / notifications |

### editing
| keys | does |
|---|---|
| `saiw"` / `sd'` / `sr)'` | surround: add / delete / replace (mini.surround) |
| `ci(` `daf` `cia` `yiq` `vib` | text objects incl. function call `f`, argument `a`, quote `q`, bracket `b` (mini.ai) |
| `gcc` / `gc{motion}` | comment line / motion |
| `J` / `K` (visual) | move selection down / up |
| (automatic) | autosave: a file is saved a moment after each change (leaving insert mode, `u`, `dw`, ...) and at once when you leave it, the tmux pane or nvim; never mid-typing. Not commit messages, temp files outside a repo, oil or Claude's diffs, or a file changed on disk (you're told). `:q!` no longer discards: `u` (undo survives restarts) or `<leader>ut` |
| `Ctrl-s` / `:w` | save and format (autosaves skip the formatter) |
| `Ctrl-a` / `Ctrl-e` (insert, `:` line) | start of line (first non-blank, again for column 0) / end of line; in tmux press `Ctrl-a` twice |
| `Alt-Backspace` (insert, `:` line) | delete the word before the cursor |
| `Ctrl-d` / `Ctrl-u` / `n` / `N` | scroll / search, cursor stays centred |
| `za` `zc` `zo` `zR` `zM` | folds (treesitter) |
| `[x` · `<leader>tc` | jump to enclosing function/class · toggle sticky context header |

### files, git, buffers, windows
| keys | does |
|---|---|
| `-` | file browser (oil): edit the listing like a buffer, `:w` applies renames/moves/deletes |
| `Shift-h` / `Shift-l` · `<leader>1`…`9` | prev / next buffer · jump to buffer N |
| `<leader>x` · `<leader>bp` / `<leader>bo` | close buffer · pin / close others |
| `:q` | closes the buffer, or quits if it's the last one |
| `]c` `[c` · `<leader>hs` `hr` `hp` `hb` `hd` | next/prev git hunk · stage / reset / preview / blame / diff |
| `<leader>gg` / `<leader>gl` / `<leader>gB` | lazygit / file log / open on GitHub |
| `<leader>tb` | toggle inline git blame |
| `Ctrl-h/j/k/l` | move between splits, terminal splits (Claude) and tmux panes; `Ctrl-k` works from insert mode too, and all four from a selection: `V` some lines, `Ctrl-j` down into Claude, and they're its context. Back in a terminal you left typing, you keep typing |
| `Ctrl-w H` / `J` / `K` / `L` | move this split to the far left / bottom / top / right, full height or width. Learn's README and code side by side with Claude across the bottom: `Ctrl-w J` in Claude's split (`Esc Esc` first, as in any terminal split) |
| `Ctrl-w r` / `R` · `Ctrl-w x` | rotate the splits in this row or column · swap this split with the next |
| `Ctrl-w =` · `Ctrl-w T` | even out split sizes · move this split to a tab of its own |
| `<leader>tt` or `Ctrl-/` | toggle terminal (a floating one keeps `Ctrl-h/j/k/l` for its program) |
| `<leader>bs` | restore this directory's session (files and splits from last time) |
| `<leader>tz` | toggle zen mode (centred, no bars) |
| `<leader>ut` | undotree |
| `<leader>tm` · `<leader>tw` · `<leader>ts` · `<leader>tr` | toggle markdown render · wrap · spell · relative numbers |
| `<leader>ta` | toggle autosave |

### Claude Code
| keys | does |
|---|---|
| `<leader>ac` / `<leader>af` | toggle / focus Claude panel |
| `<leader>ab` · `<leader>as` (visual) | add current file · send selection, then jump to Claude's prompt |
| `<leader>aa` / `<leader>ad` | accept / deny Claude's diff |

### screen
| shows | where |
|---|---|
| start screen | `nvim` with no file: `f` find · `g` grep · `r` recent · `s` restore session · `l` learn · `n` new · `c` config · `L` Lazy · `q` quit |
| statusline | mode pill · git branch and diff · file · diagnostics … macro `REC @q` · learn exercise · tasks · language servers · line:column pill (styled like the tmux bar) |
| left gutter | marks and diagnostics, numbers, then git changes and folds |

### keeping it healthy
| command | does |
|---|---|
| `:Lazy` | plugins (updated nightly by CI, tested, then `dotfiles update`; `:Lazy sync` tries newer ones now) |
| `:Mason` | language servers / formatters / debuggers |
| `:checkhealth` | diagnose anything |
| `nvim --headless -c 'luafile ~/.config/nvim/scripts/smoke.lua'` | end-to-end test of every language |
| `python3 ~/.config/nvim/scripts/interactive.py` | keys typed through a private tmux into nvim: navigation, Claude's split, editing keys, statusline |

---

## learn & train (all offline)

Start here: `learn` for exercises, `:Dojo` for vim skills, `play` for everything else. Roadmap: [learn/ROADMAP.md](learn/ROADMAP.md).

### learn (exercises with tests, stars and XP)
| cmd / keys | does |
|---|---|
| `learn` | dashboard: level, XP, streak, next up |
| `learn <Tab>` | every course, plus the commands |
| `learn <track>` | open that course's next exercise in nvim (same as `learn next <track>`) |
| `learn prev [track]` | the exercise before the current one (`<leader>lp` in nvim) |
| `learn list <track>` / `learn next` | exercises with ★ / next exercise where you left off (inside one: the next open one after it) |
| `learn check` · `hint` · `solution` · `giveup` | run checks on the saved files · next hint (caps ★) · reference after passing |
| `learn catchup [stage]` | project tracks: back up your files to `.learn/backup/`, copy in the stage's reference (caps ★), so the next stage starts from working code |
| `learn reset <track>/<slug>` · `learn reset <project>` | replay an exercise (deletes it; a project stage: clears its score, keeps the code) · start a whole project over |
| `learn docs <lang>` | offline docs (cppreference, Python, Haskell, Swift book, Verilator) |
| `<leader>ll` / `<leader>ln` / `<leader>lp` | pick exercise / next / previous exercise (inside nvim) |
| `<leader>lc` / `<leader>lh` | check in bottom panel / hint float |
| `<leader>ls` `<leader>lr` `<leader>ld` `<leader>lD` | solution / README / dashboard / docs |
| `<leader>lC` | catch up a project stage from its reference (asks first) |
| `WAVES=1 learn check` | SystemVerilog: also dump `wave.vcd` → `surfer wave.vcd` |

Tracks: `shell` (35 grep/rg/sed/awk levels, golf par for ★★★) · `python-koans` `c-koans` `cpp-koans` `swift-koans` `haskell-koans` · `systemverilog` (22, gates → UVM-style) · Exercism `python` `c` `cpp` `swift`. Project tracks grow one program over stages in one workspace (`~/learn/workspace/<track>/`): each check runs every stage so far, `learn list <track>` shows `stage N/M`.

### :Dojo (vim golf for motions and this config)
| cmd | does |
|---|---|
| `:Dojo` / `:Dojo next` | belt menu (white → black) / next unsolved challenge |
| `:Dojo <id>` / `:Dojo stats` / `:Dojo quit` | play one (e.g. `g-03`) / XP + streak / leave |
Par = keystrokes: ★★★ ≤ par, ★★ ≤ 1.5× par. The black belt drills this config's keymaps.

### play (games and trainers menu)
| cmd | does |
|---|---|
| `play` · `play <name>` · `play --list` | fzf menu (Train: nvim → Train: terminal → Play) · launch one · list |
| `:Games` | the same, inside nvim |
| `:VimBeGood` · `:TrainWord` `:TrainUpDown` `:TrainTextObj` | motion drills |
| `:Typr` / `:Speedtyper` | typing practice |
| `:Hardtime toggle` / `:Hardtime report` | motion coach (on, hints only) / your worst habits |
| `play gameshell` · `play murder-mystery` · `play bashcrawl` | shell missions · grep detective · cd/ls dungeon |
| `play grep-exercises` `sed-exercises` `awk-exercises` | interactive text-processing puzzles |
| `play doom` · `play zork1` · `play nethack` · `play vitetris` … | DOOM in nvim, Zork I–III, roguelikes, arcade classics ([docs/games.md](docs/games.md)) |

---

## music (tamp)

[plexamp-tui](https://github.com/samayc16/plexamp-tui) (`tamp`) plays your Plex library, or controls and follows Plexamp on your phone, Mac or headless box (`o`). The first run signs you in with a link (`c` copy, `o` open, or scan the QR code). `tamp --demo` needs no server; `?` inside lists every key.

| keys | does |
|---|---|
| `enter` / double-click · `m` / right-click | play from here or open · everything you can do with this row |
| `space` · `n` `p` · `[` `]` · `-` `+` | pause · next / previous · seek 10 s · volume (click or drag the progress bar to seek; click a lyric line to jump there) |
| `/` · `1`–`8` · `esc` | search as you type · home, artists, albums, playlists, stations, recent, liked, queue · back |
| `a` · `N` · `r` · `s` | add to Up Next · play next · radio from this · shuffle-play |
| `J` `K` (shift+↓↑) · `d` · drag | in the queue: move a track · remove · reorder with the mouse (playing here; on a phone you can add and jump) |
| `F` · `L` · `i` · `o` | full-screen player · lyrics · track info · play on another device |
| `f` / `*` · `P` · `w` · `z` · `T` | like · add to playlist · save the queue as a playlist · sleep timer · theme (auto: from the album art) |
| `tamp status` · `tamp toggle` `next` `prev` | what's playing (shown in the tmux bar) · control from scripts and keys |
| `Alt+p` · `Alt+n` (tmux, anywhere) | play / pause · next, whatever tamp is playing on |

---

## kitty

Monokai Pro palette, `MesloLGM Nerd Font`, OSC52 clipboard (so `copy` and nvim yank work over SSH). Shared settings in `kitty/kitty.conf`; OS-specific ones in `kitty/macos.conf` (Option sends Alt) and `kitty/linux.conf`.

| keys | does |
|---|---|
| `Cmd-t` / `Cmd-w` | new tab (cwd) / close tab |
| `Cmd-1` … `5`, `Cmd-←/→` | switch tabs |
| `Cmd-Shift-Enter` | new window (cwd) |
| `Cmd-=` / `Cmd--` / `Cmd-0` | font size |
| `Cmd-k` | clear scrollback |

On Linux: `Ctrl-Shift-t` / `Ctrl-Shift-Enter` new tab / window in cwd, `Ctrl-Alt-1…9` go to tab, `Ctrl-Shift-=` / `-` font size.

---

## git

| cmd | does |
|---|---|
| `git lg` | graph log, all branches |
| `git st` | short status |
| `git co` / `br` / `cm` | checkout / branch / commit -m |
| `git amend` | amend without editing message |
| `git undo` | soft-reset last commit |
| `git stash-all` | stash including untracked |

Defaults: `pull.rebase`, `push.default=current`, `init.defaultBranch=main`, delta side-by-side pager, `gh` as credential helper. Global ignore at `~/.config/git/ignore` (`.claude/settings.local.json`, `.DS_Store`).

---

## Claude Code

Status line (Monokai):

```
Opus 5 │ effort high │ ~/repo/src │  main │ ctx 32% │ 5h 3% · in 4h 34m │ 7d 22% │ $26.58 │ +142 -37
```

model · effort · directory (bold leaf) · branch · context % (green → yellow → orange → pink) · 5h limit + reset countdown · 7d limit · session cost · diff stats. Segments hide when their data is absent.

**SessionStart hook:** if `.claude/SKILLS.md` exists in the cwd or any parent, its contents are injected into context at session start — a per-project always-on prompt without a global rule.

| cmd | does |
|---|---|
| `/help` | full list |
| `/rename <name>` | name the session |
| `/clear` | clear context |
| `/model` | switch model |
| `/fast` | toggle fast mode |
| `/loop <interval> <cmd>` | recurring prompts |

---

## Codex

`codex/config.toml` is copied once to `~/.codex/config.toml` (yours to edit; it never comes back here): xhigh reasoning, multi-agent on, native status line with the same segments as Claude's. It starts cautious: `approval_policy = "on-request"`, `sandbox_mode = "workspace-write"`.
