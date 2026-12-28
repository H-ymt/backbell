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
  firstRunTestNotification: boolean;
}

export interface PublicSettings {
  host: string;
  apiKeySet: boolean;
  pollIntervalSecs: number;
  firstRunTestNotification: boolean;
  minPollIntervalSecs: number;
}

export interface AppStatus {
  kind: PollStatusKind;
  message: string;
  paused: boolean;
  lastCheckedAt: string | null;
  unreadCount: number;
  trayLabel: string;
}

export interface NotificationItem {
  id: number;
  alreadyRead: boolean;
  reason: number;
  summary: string;
  issueKey: string | null;
  url: string;
  created: string | null;
  senderName: string | null;
  body: string | null;
}

export interface ConnectionTestResult {
  ok: boolean;
  userName: string | null;
  userId: string | null;
  error: string | null;
}
