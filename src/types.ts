export type PollStatusKind =
  | "idle"
  | "polling"
  | "paused"
  | "missing_key"
  | "auth_error"
  | "network_error"
  | "rate_limited"
  | "ok"
  | "error";

export interface Settings {
  host: string;
  apiKey: string;
  pollIntervalSecs: number;
}

export interface PublicSettings {
  host: string;
  apiKeySet: boolean;
  pollIntervalSecs: number;
  minPollIntervalSecs: number;
  notifyAssigned: boolean;
}

export type Appearance = "system" | "light" | "dark";

export interface AppStatus {
  kind: PollStatusKind;
  message: string;
  paused: boolean;
  pausedUntil: string | null;
  lastCheckedAt: string | null;
  trayLabel: string;
  unreadCount: number;
}

export interface NotificationItem {
  id: number;
  alreadyRead: boolean;
  reason: number;
  reasonLabel: string;
  summary: string;
  key: string | null;
  url: string;
  created: string | null;
  senderName: string | null;
  body: string | null;
}

export type RemindWhen = "inOneHour" | "tomorrowMorning";

/** `at` は再通知する時刻（UNIX 秒）。 */
export interface Reminder {
  id: number;
  at: number;
}

export interface ConnectionTestResult {
  ok: boolean;
  userName: string | null;
  userId: string | null;
  error: string | null;
}
