import { invoke } from "@tauri-apps/api/core";
import type {
  Appearance,
  AppStatus,
  ConnectionTestResult,
  NotificationItem,
  PollIntervalSecs,
  PublicSettings,
  Reminder,
  RemindWhen,
} from "./types";

export interface CommandMap {
  get_settings: { args: undefined; result: PublicSettings };
  set_host: { args: { host: string }; result: PublicSettings };
  set_api_key: { args: { apiKey: string }; result: PublicSettings };
  set_poll_interval: { args: { secs: PollIntervalSecs }; result: void };
  set_notify_assigned: { args: { enabled: boolean }; result: void };
  get_appearance: { args: undefined; result: Appearance };
  set_appearance: { args: { appearance: Appearance }; result: void };
  get_status: { args: undefined; result: AppStatus };
  get_recent_notifications: { args: undefined; result: NotificationItem[] };
  get_open_error: { args: undefined; result: string | null };
  test_connection: { args: { host: string; apiKey: string }; result: ConnectionTestResult };
  send_test_notification: { args: undefined; result: void };
  open_api_key_page: { args: { host: string }; result: string };
  get_autostart: { args: undefined; result: boolean };
  set_autostart: { args: { enabled: boolean }; result: boolean };
  check_now: { args: undefined; result: AppStatus };
  pause_for: { args: { minutes: number | null }; result: AppStatus };
  resume_polling: { args: undefined; result: AppStatus };
  hide_window: { args: undefined; result: void };
  open_notification: { args: { item: NotificationItem }; result: void };
  mark_notification_read: { args: { item: NotificationItem }; result: void };
  open_link: { args: { url: string }; result: void };
  get_reminders: { args: undefined; result: Reminder[] };
  remind_later: { args: { id: number; when: RemindWhen }; result: number };
  cancel_reminder: { args: { id: number }; result: void };
  check_update: { args: undefined; result: string | null };
  install_update: { args: undefined; result: void };
}

type ZeroArgCommand = {
  [K in keyof CommandMap]: CommandMap[K]["args"] extends undefined ? K : never;
}[keyof CommandMap];

type ArgCommand = Exclude<keyof CommandMap, ZeroArgCommand>;

export function invokeCommand<K extends ZeroArgCommand>(
  command: K,
): Promise<CommandMap[K]["result"]>;
export function invokeCommand<K extends ArgCommand>(
  command: K,
  args: CommandMap[K]["args"],
): Promise<CommandMap[K]["result"]>;
export function invokeCommand<K extends keyof CommandMap>(
  command: K,
  args?: CommandMap[K]["args"],
): Promise<CommandMap[K]["result"]> {
  return args === undefined ? invoke(command) : invoke(command, args);
}
