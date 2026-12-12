// type declarations the code editor uses for autocomplete. they describe the
// parts of sol (and the discord.js objects it hands you) that bots use most;
// the real types live in the exported project.

declare module "discord" {
  export interface user {
    id: string;
    username: string;
    displayName: string;
    tag: string;
    bot: boolean;
    createdAt: Date;
    createdTimestamp: number;
    displayAvatarURL(options?: { size?: number }): string;
    send(content: string | { content?: string; embeds?: unknown[] }): Promise<message>;
    toString(): string;
  }
  export interface role {
    id: string;
    name: string;
    color: number;
    position: number;
    toString(): string;
  }
  export interface guild_member {
    id: string;
    user: user;
    displayName: string;
    nickname: string | null;
    joinedAt: Date | null;
    joinedTimestamp: number | null;
    roles: { cache: Map<string, role>; add(role: string, reason?: string): Promise<unknown>; remove(role: string, reason?: string): Promise<unknown> };
    kick(reason?: string): Promise<unknown>;
    ban(options?: { reason?: string }): Promise<unknown>;
    timeout(ms: number | null, reason?: string): Promise<unknown>;
    setNickname(nickname: string | null, reason?: string): Promise<unknown>;
    toString(): string;
  }
  export interface guild {
    id: string;
    name: string;
    memberCount: number;
    ownerId: string;
    iconURL(): string | null;
    members: { fetch(id: string): Promise<guild_member> };
    channels: { fetch(id: string): Promise<channel | null> };
  }
  export interface channel {
    id: string;
    name?: string;
    isSendable(): boolean;
    send(content: string | { content?: string; embeds?: unknown[]; components?: unknown[] }): Promise<message>;
    toString(): string;
  }
  export interface message {
    id: string;
    content: string;
    url: string;
    author: user;
    member: guild_member | null;
    guild: guild | null;
    channel: channel;
    createdAt: Date;
    reply(content: string | { content?: string; embeds?: unknown[] }): Promise<message>;
    react(emoji: string): Promise<unknown>;
    delete(): Promise<unknown>;
  }
  export interface attachment {
    url: string;
    name: string;
    size: number;
    contentType: string | null;
  }
}

declare module "sol" {
  import type { user, guild, guild_member, channel, message, attachment, role } from "discord";

  export type duration = number | string;

  export interface embed_options {
    title?: string;
    description?: string;
    /** "primary" | "success" | "warning" | "error" or any color */
    color?: "primary" | "success" | "warning" | "error" | number | string;
    url?: string;
    fields?: { name: string; value: string; inline?: boolean }[];
    footer?: string | { text: string; icon_url?: string };
    author?: string | { name: string; icon_url?: string; url?: string };
    thumbnail?: string;
    image?: string;
    timestamp?: boolean | Date | number;
  }
  export interface embed_builder {
    setTitle(title: string): this;
    setDescription(text: string): this;
    addFields(...fields: { name: string; value: string; inline?: boolean }[]): this;
  }

  export interface reply_options {
    content?: string;
    embeds?: unknown[];
    components?: unknown[];
    files?: unknown[];
    /** only the user who ran the command can see it */
    ephemeral?: boolean;
    /** false stops the message from pinging anyone */
    mentions?: boolean;
  }
  export type reply_input = string | embed_builder | reply_options;

  export interface kv_store {
    get<t = unknown>(key: string): t | undefined;
    get<t>(key: string, fallback: t): t;
    set(key: string, value: unknown): void;
    delete(key: string): boolean;
    has(key: string): boolean;
    keys(): string[];
    entries<t = unknown>(): [string, t][];
    scope(prefix: string): kv_store;
  }

  export interface logger {
    debug(...args: unknown[]): void;
    info(...args: unknown[]): void;
    warn(...args: unknown[]): void;
    error(...args: unknown[]): void;
  }

  export interface sol_bot {
    client: { user: user | null; guilds: { cache: Map<string, guild> }; ws: { ping: number } };
    log: logger;
    store: kv_store;
    owner_ids: Set<string>;
  }

  export interface base_ctx {
    bot: sol_bot;
    user: user;
    member: guild_member | null;
    guild: guild | null;
    channel: channel | null;
    store: kv_store;
    log: logger;
    in_guild: boolean;
    is_owner: boolean;
    /** reply, edit the deferred reply or follow up — whichever is valid */
    reply(input: reply_input): Promise<void>;
    /** acknowledge now, answer later (15 minutes instead of 3 seconds) */
    defer(ephemeral?: boolean): Promise<void>;
    follow_up(input: reply_input): Promise<void>;
    edit(input: reply_input): Promise<void>;
    embed(options?: embed_options): embed_builder;
    success(text: string, title?: string): Promise<void>;
    warn(text: string, title?: string): Promise<void>;
    error(text: string, title?: string): Promise<void>;
    show_modal(modal: unknown): Promise<void>;
  }
  export interface command_ctx extends base_ctx {
    command_name: string;
    subcommand: string | null;
  }
  export interface component_ctx extends base_ctx {
    params: string[];
    values: string[];
    is_button: boolean;
    is_select: boolean;
    is_modal: boolean;
    field(id: string): string;
    update(input: reply_input): Promise<void>;
    ack(): Promise<void>;
  }
  export interface context_menu_ctx extends base_ctx {
    target_user: user | null;
    target_member: guild_member | null;
    target_message: message | null;
  }

  // ---- options ----
  export interface option_def<v = unknown, r extends boolean = boolean> {
    readonly kind: string;
    readonly description: string;
    readonly required: r;
    readonly __value: v;
  }
  type is_required<c> = c extends { required: true } ? true : false;
  type choice_values<c, fallback> = c extends { choices: readonly (infer item)[] }
    ? item extends { value: infer v }
      ? v
      : item
    : fallback;
  interface autocomplete_ctx {
    query: string;
    bot: sol_bot;
    get(name: string): string | number | boolean | null;
  }
  type autocomplete_fn = (ctx: autocomplete_ctx) => readonly (string | { name: string; value: string | number })[] | Promise<readonly (string | { name: string; value: string | number })[]>;
  interface base_config {
    required?: boolean;
  }
  interface string_config extends base_config {
    choices?: readonly (string | { name: string; value: string })[];
    min_length?: number;
    max_length?: number;
    autocomplete?: autocomplete_fn;
  }
  interface number_config extends base_config {
    choices?: readonly (number | { name: string; value: number })[];
    min?: number;
    max?: number;
    autocomplete?: autocomplete_fn;
  }
  export const opt: {
    string<const c extends string_config>(description: string, config?: c): option_def<choice_values<c, string>, is_required<c>>;
    integer<const c extends number_config>(description: string, config?: c): option_def<choice_values<c, number>, is_required<c>>;
    number<const c extends number_config>(description: string, config?: c): option_def<choice_values<c, number>, is_required<c>>;
    boolean<const c extends base_config>(description: string, config?: c): option_def<boolean, is_required<c>>;
    user<const c extends base_config>(description: string, config?: c): option_def<user, is_required<c>>;
    channel<const c extends base_config>(description: string, config?: c): option_def<channel, is_required<c>>;
    role<const c extends base_config>(description: string, config?: c): option_def<role, is_required<c>>;
    mentionable<const c extends base_config>(description: string, config?: c): option_def<user | role, is_required<c>>;
    attachment<const c extends base_config>(description: string, config?: c): option_def<attachment, is_required<c>>;
  };
  export type option_map = Record<string, option_def<any, boolean>>;
  export type parsed_args<o extends option_map> = {
    -readonly [key in keyof o]: o[key] extends option_def<infer v, infer r> ? (r extends true ? v : v | null) : never;
  };

  // ---- guards ----
  export type guard = (ctx: base_ctx) => true | false | string | Promise<true | false | string>;
  export const guild_only: guard;
  export const dm_only: guard;
  export const owner_only: guard;
  export const nsfw_only: guard;
  export function has_permissions(...names: string[]): guard;
  export function bot_has_permissions(...names: string[]): guard;
  export function users_only(...ids: string[]): guard;
  export function any_of(...guards: guard[]): guard;

  // ---- defining things ----
  interface runnable_shared {
    guards?: guard[];
    /** per-user cooldown like "5s" or 5000 */
    cooldown?: duration;
    ephemeral?: boolean;
    defer?: boolean;
  }
  interface command_shared extends runnable_shared {
    /** defaults to the file name */
    name?: string;
    description: string;
    category?: string;
    default_member_permissions?: string[];
    guild_only?: boolean;
    nsfw?: boolean;
    hidden?: boolean;
  }
  export interface simple_command<o extends option_map> extends command_shared {
    options?: o;
    run(ctx: command_ctx, args: parsed_args<o>): unknown;
  }
  export interface subcommand_def<o extends option_map> extends runnable_shared {
    description: string;
    options?: o;
    run(ctx: command_ctx, args: parsed_args<o>): unknown;
  }
  export function define_command<o extends option_map = {}>(def: simple_command<o>): unknown;
  export function define_command(def: command_shared & { subcommands: Record<string, subcommand_def<any>> }): unknown;
  export function define_subcommand<o extends option_map = {}>(def: subcommand_def<o>): subcommand_def<o>;
  export function define_event(def: { name: string; once?: boolean; run(bot: sol_bot, ...args: any[]): unknown }): unknown;
  export function define_component(def: runnable_shared & { id?: string; run(ctx: component_ctx): unknown }): unknown;
  export function define_context_menu(def: runnable_shared & { name?: string; type: "user" | "message"; run(ctx: context_menu_ctx): unknown }): unknown;
  export function define_task(def: { name?: string; every: duration; run_on_start?: boolean; run(bot: sol_bot): unknown }): unknown;

  // ---- ui builders ----
  export function embed(options?: embed_options): embed_builder;
  export function button(options: { id?: string; label?: string; style?: "primary" | "secondary" | "success" | "danger" | "link"; url?: string; emoji?: string; disabled?: boolean }): unknown;
  export function select(options: { id: string; placeholder?: string; min?: number; max?: number; options: { label: string; value: string; description?: string }[] }): unknown;
  export function row(...components: unknown[]): unknown;
  export function modal(options: { id: string; title: string; fields: { id: string; label: string; style?: "short" | "paragraph"; placeholder?: string; required?: boolean; min_length?: number; max_length?: number; value?: string }[] }): unknown;
  export function custom_id(name: string, ...params: (string | number | boolean)[]): string;
  export function parse_duration(input: duration): number;
  export function format_duration(ms: number): string;
}

declare module "sol/runtime" {
  import type { user, guild, guild_member, channel, message } from "discord";
  import type { sol_bot, base_ctx } from "sol";

  export type vars_map = Record<string, unknown>;
  export type args_map = Record<string, unknown>;
  export interface reply_payload {
    content?: string;
    embeds?: unknown[];
    ephemeral?: boolean;
  }
  /** everything an action can touch, the same shape for commands and events */
  export interface scope {
    bot: sol_bot;
    user: user | null;
    member: guild_member | null;
    guild: guild | null;
    channel: channel | null;
    message: message | null;
    reply(payload: reply_payload): Promise<void>;
    defer(ephemeral: boolean): Promise<void>;
  }
  export function command_scope(ctx: base_ctx): scope;
  export function event_scope(bot: sol_bot, parts: Partial<Pick<scope, "user" | "member" | "guild" | "channel" | "message">>): scope;
  /** replace {tokens} like {user.mention} or {var.coins} */
  export function fill(template: string, s: scope, args: args_map, vars: vars_map): string;
  export function sleep(ms: number): Promise<void>;
  export function wait_for(duration: string): Promise<void>;
  export function random_int(min: number, max: number): number;
  export function pick<t>(items: t[]): t | undefined;
  export function compare(left: string, operator: "equals" | "not equals" | "contains" | "greater than" | "less than" | "is empty" | "is not empty", right: string): boolean;
  export function math(left: number, operator: "+" | "-" | "*" | "/" | "%", right: number): number;
  export function store_key(s: scope, per: "server" | "user" | "global", key: string): string;
  export function store_add(s: scope, per: "server" | "user" | "global", key: string, amount: number): number;
  export function send_to_channel(s: scope, channel_id: string, content: string): Promise<void>;
  export function target_member(s: scope, args: args_map, option: string): Promise<guild_member | null>;
  export function add_role(s: scope, args: args_map, option: string, role_id: string): Promise<void>;
  export function remove_role(s: scope, args: args_map, option: string, role_id: string): Promise<void>;
  export function kick(s: scope, args: args_map, option: string, reason: string): Promise<void>;
  export function ban(s: scope, args: args_map, option: string, reason: string): Promise<void>;
  export function timeout(s: scope, args: args_map, option: string, duration: string, reason: string): Promise<void>;
  export function set_nickname(s: scope, args: args_map, option: string, nickname: string): Promise<void>;
}

/** your module scripts, as "sol/scripts/<name>" */
declare module "sol/scripts/*" {
  const script: Record<string, (s: import("sol/runtime").scope, args: Record<string, any>, vars: Record<string, any>) => unknown>;
  export = script;
}
