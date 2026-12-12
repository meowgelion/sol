# sol ui

a visual discord bot maker for [sol](https://github.com/meowgelion/sol). stack up actions, wire up a node graph, or bring your own javascript — then export it as a real sol bot and run it from the app.

built with [slint](https://slint.dev) and rust, styled after winui 3 (fluent, light and dark).

![node graph](docs/node_graph.png)

## what it does

- **commands made of actions** — pick from a searchable palette (reply, embeds, dms, roles, kick/ban/timeout, wait, random, variables, saved data, counters, scripts, inline js...) and edit each step in a properties panel. add slash command options and read them back as `{option.name}`.
- **folders** — drag commands onto a folder to group them, between commands to reorder, or below the list to take them out. folders collapse and rename inline; they're only for the list and don't change the export.
- **node graph** — switch a command to a graph to branch with if / else nodes. drag nodes around, pan, zoom, click a port then a node to connect them. tidy up lays it out for you; any action list converts to a graph in one click.
- **events** — run actions when a member joins or leaves, a message is sent (with an optional prefix like `!ping`, so classic text commands work too), the bot starts or joins a server.
- **your own javascript** — import `.js` files as modules whose functions actions and nodes can call, or as complete hand-written sol commands.
- **a real code editor** — the code tab and the scripts page use monaco (the editor from vs code): syntax colors, bracket pairs, and autocomplete that knows sol, `ctx` / `s`, and each command's options. the code tab updates live as you change actions; start typing in it and that command becomes hand-written code ("built with: code"), which you can discard to go back.
- **themes** — follow windows, light, dark grey or true black, with six accent colors.
- **export + run** — writes plain, readable typescript into a sol project (see the code tab on any command), turns on the gateway intents your events need, writes your token to `.env` and runs the bot with live console output.

| commands + folders | code editor | run bot (black theme) |
| --- | --- | --- |
| ![commands](docs/commands.png) | ![code editor](docs/code_editor.png) | ![run bot](docs/run_bot.png) |

## getting started

build it with rust 1.88+:

```sh
cargo build --release      # target/release/sol_ui.exe
```

you'll also want [node.js](https://nodejs.org) 22+ and git for running bots. the code editor uses webview2, which ships with windows 11, and loads monaco from jsdelivr the first time (webview2 usually caches it after that). without either, the code tab and scripts page fall back to a plain text box.

1. **home → open example** to look around, or start a new project.
2. build commands and events.
3. **run bot** → **get sol** downloads a fresh sol bot (or **browse** to one you have). paste your bot token from the [developer portal](https://discord.com/developers/applications), optionally a server id for instant command updates, and press **start**.

projects save as `.solui` json files. the token is only ever written to the sol folder's `.env`, and once saved it shows as `saved in .env ••••9f3a`.

note: "get sol" downloads [meowgelion/sol](https://github.com/meowgelion/sol), which is private right now, so it only works for accounts with access to it.

## text tokens

any text field can use tokens that are filled in when the bot runs:

| token | becomes |
| --- | --- |
| `{user}` `{user.mention}` `{user.id}` `{user.avatar}` | whoever ran the command / triggered the event |
| `{server}` `{server.id}` `{server.members}` | the server |
| `{channel}` `{channel.mention}` | the channel |
| `{message}` | the message text (message events) |
| `{option.who}` `{option.who.id}` `{option.who.name}` | a command option (users become mentions) |
| `{var.coins}` | a variable set by an earlier action |
| `{date}` `{time}` | right now |

## scripts

**modules** export functions that get `(s, args, vars)`:

```js
export async function run(s, args, vars) {
  await s.reply({ content: `hi ${s.user?.username}` });
  return 42; // saved to a variable if the action asks for one
}
```

`s` has `bot`, `user`, `member`, `guild`, `channel`, `message`, `reply(...)`. call it from a **run script** action or node, or set a command to **built with: script**.

**command scripts** are full sol command files (`define_command(...)`). imports from `"sol"` are pointed at the framework on export.

## what export writes

```
src/commands/sol_ui/<command>.ts     one file per command
src/events/sol_ui/<n>_<event>.ts     one file per event handler
src/sol_ui/runtime.ts                helpers the generated code uses
src/sol_ui/scripts/<module>.ts       your javascript modules
src/sol_ui/intents.ts                intents your events need (src/index.ts is pointed at it once)
```

those folders belong to sol ui and are rewritten on every export; everything else in the bot is yours. you can also export without the window:

```sh
sol_ui --export my_bot.solui path/to/sol
sol_ui --export --example path/to/sol
```

ci does exactly that with the example project and runs sol's typecheck, lint and validate on the result. because sol is private, that job needs a `SOL_TOKEN` repository secret (a token that can read meowgelion/sol) and skips itself without one. the rest of ci (fmt, clippy, tests) runs on every push; no release builds are made there.

## project layout

```
ui/                    slint markup
  app.slint            window, navigation, theme switching, shortcuts
  bridge.slint         every property and callback rust and slint share
  actions_editor.slint action list, palette, properties panel
  pages/               one file per page
src/
  catalog.rs           every action and event: fields, defaults, descriptions
  codegen.rs           project -> typescript
  graph.rs             graph helpers + graph -> code
  export.rs            writing files into a sol project
  runner.rs            running npm / git with streamed output
  *_page.rs, commands.rs, events.rs, scripts.rs   page logic
  code_editor.rs       the monaco webview (windows) and its fallback
  code_tab.rs          which document the editor shows, live updates
  folders.rs           command folders and drag and drop
templates/runtime.ts   the helper module exported with every bot
templates/editor.html  the monaco page
templates/sol.d.ts     types that power autocomplete in the editor
```

adding an action means one entry in `catalog.rs` and one arm in `codegen.rs::emit_action`; it then shows up in the palette, the properties panel and the node graph.

## development

```sh
cargo test                                  # unit tests incl. codegen + export
cargo clippy --all-targets -- -D warnings
cargo clippy --target x86_64-pc-windows-msvc --all-targets   # checks the windows-only webview code from any os
cargo fmt --check
cargo run -- --example --page graph         # open the example straight on a page
```

## slint licensing

slint is free for desktop apps under its royalty-free license as long as the app credits it, which the about card in settings does (the `AboutSlint` badge). pick a license for this repo before publishing builds.
