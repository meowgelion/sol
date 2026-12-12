# sol ui

a visual discord bot maker for [sol](https://github.com/meowgelion/sol). stack up actions, wire up a node graph, or bring your own javascript — then export it as a real sol bot and run it from the app.

built with [slint](https://slint.dev) and rust, styled after winui 3 (fluent, light and dark).

![node graph](docs/node_graph.png)

## what it does

- **commands made of actions** — pick from a searchable palette (reply, embeds, dms, roles, kick/ban/timeout, wait, random, variables, saved data, counters, scripts, inline js...) and edit each step in a properties panel. add slash command options and read them back as `{option.name}`.
- **node graph** — switch a command to a graph to branch with if / else nodes. drag nodes around, pan, zoom, click a port then a node to connect them. tidy up lays it out for you; any action list converts to a graph in one click.
- **events** — run actions when a member joins or leaves, a message is sent (with an optional prefix like `!ping`, so classic text commands work too), the bot starts or joins a server.
- **your own javascript** — import `.js` files as modules whose functions actions and nodes can call, or as complete hand-written sol commands.
- **export + run** — writes plain, readable typescript into a sol project (see the code tab on any command), turns on the gateway intents your events need, writes your token to `.env` and runs the bot with live console output.

| commands | events | run bot |
| --- | --- | --- |
| ![commands](docs/commands.png) | ![events](docs/events.png) | ![run bot](docs/run_bot.png) |

## getting started

download `sol_ui.exe` from the latest [ci run](../../actions) (artifacts → `sol_ui-windows`), or build it:

```sh
cargo run --release
```

you'll also want [node.js](https://nodejs.org) 22+ and git for running bots.

1. **home → open example** to look around, or start a new project.
2. build commands and events.
3. **run bot** → **get sol** downloads a fresh sol bot (or **browse** to one you have). paste your bot token from the [developer portal](https://discord.com/developers/applications), optionally a server id for instant command updates, and press **start**.

projects save as `.solui` json files. the token is only ever written to the sol folder's `.env`.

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

ci does exactly that with the example project and runs sol's typecheck, lint and validate on the result.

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
templates/runtime.ts   the helper module exported with every bot
```

adding an action means one entry in `catalog.rs` and one arm in `codegen.rs::emit_action`; it then shows up in the palette, the properties panel and the node graph.

## development

```sh
cargo test                                  # unit tests incl. codegen + export
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run -- --example --page graph         # open the example straight on a page
```

## slint licensing

slint is free for desktop apps under its royalty-free license as long as the app credits it, which the about card in settings does (the `AboutSlint` badge). pick a license for this repo before publishing builds.
