import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "@fontsource-variable/inter";
import "./styles.css";
import type {
  AppStatus,
  ConnectionTestResult,
  NotificationItem,
  PublicSettings,
} from "./types";

const DEFAULT_HOST = "globetails.backlog.jp";

type TabId = "inbox" | "settings";

function el<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) {
    throw new Error(`missing element #${id}`);
  }
  return node as T;
}

function renderShell(): void {
  const root = document.getElementById("app");
  if (!root) {
    return;
  }
  root.innerHTML = `
    <div class="shell">
      <aside class="sidebar">
        <div class="sidebar-brand" data-tauri-drag-region>
          <span class="brand-mark" aria-hidden="true"></span>
          <div>
            <p class="eyebrow">Backlog</p>
            <h1>OS通知</h1>
          </div>
        </div>
        <nav class="nav" aria-label="表示切替">
          <button type="button" class="nav-item active" id="tab-inbox" aria-current="page">
            <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><path d="M3 6.5 10 3l7 3.5v7L10 17 3 13.5v-7Z" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M3 6.5 10 10l7-3.5" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>
            お知らせ
          </button>
          <button type="button" class="nav-item" id="tab-settings">
            <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><circle cx="10" cy="10" r="2.2" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M10 3.2v1.6M10 15.2v1.6M3.2 10h1.6M15.2 10h1.6M5.2 5.2l1.1 1.1M13.7 13.7l1.1 1.1M14.8 5.2l-1.1 1.1M6.3 13.7l-1.1 1.1" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>
            設定
          </button>
        </nav>
        <div class="monitor">
          <span class="monitor-dot" id="monitor-dot"></span>
          <div>
            <p class="monitor-label" id="status-badge" role="status">待機中</p>
            <small id="status-meta">最終確認: まだありません</small>
          </div>
        </div>
      </aside>

      <div class="main" id="main">
        <header class="topbar" data-tauri-drag-region>
          <div>
            <p class="crumb" id="crumb">Backlog / お知らせ</p>
            <h2 id="page-title">お知らせ</h2>
          </div>
          <div class="quick-actions">
            <button type="button" id="check-now">今すぐ確認</button>
            <button type="button" class="secondary" id="toggle-pause">一時停止</button>
          </div>
        </header>

        <p class="status-line" id="status-message">読み込み中…</p>

        <section class="panel" id="panel-inbox" aria-labelledby="page-title">
          <div class="group-card">
            <div class="panel-head">
              <h3>最近の未読お知らせ</h3>
              <span class="count" id="unread-count">0</span>
            </div>
            <p class="empty" id="notifications-empty">未読お知らせはありません。</p>
            <ul class="notifications" id="notifications-list" aria-label="最近の未読お知らせ"></ul>
          </div>
        </section>

        <section class="panel" id="panel-settings" aria-labelledby="page-title" hidden>
          <form id="settings-form">
            <h3 class="section-title">接続</h3>
            <div class="group-card">
              <div class="setting-row">
                <div>
                  <label for="host">Backlog スペースホスト</label>
                  <p class="hint">接続先の Backlog スペースです。</p>
                </div>
                <input id="host" name="host" type="text" autocomplete="off" value="${DEFAULT_HOST}" />
              </div>
              <div class="setting-row">
                <div>
                  <label for="api-key">Backlog API キー</label>
                  <p class="hint" id="api-key-hint">保存済みキーがある場合、空のまま保存すると既存キーを維持します。</p>
                </div>
                <input id="api-key" name="apiKey" type="password" autocomplete="off" placeholder="未設定" />
              </div>
              <div class="setting-row">
                <div>
                  <p class="row-title">接続テスト</p>
                  <p class="hint">読み取り専用の自分情報 API で資格情報を確認します。</p>
                </div>
                <button type="button" class="secondary" id="test-connection">接続テスト</button>
              </div>
            </div>

            <h3 class="section-title">ポーリング</h3>
            <div class="group-card">
              <div class="setting-row">
                <div>
                  <label for="interval">ポーリング間隔（秒）</label>
                  <p class="hint" id="interval-hint">最小値は起動後に表示します。デフォルトは 60 秒です。</p>
                </div>
                <input id="interval" name="interval" type="number" min="15" step="1" value="60" />
              </div>
              <div class="setting-row">
                <div>
                  <p class="row-title">一時停止</p>
                  <p class="hint">自動確認を止めます。今すぐ確認は一時停止中でも使えます。</p>
                </div>
                <label class="toggle">
                  <input id="settings-pause" type="checkbox" role="switch" />
                  <span id="settings-pause-label">監視を一時停止</span>
                </label>
              </div>
              <div class="setting-row">
                <div>
                  <p class="row-title">初回ベースライン</p>
                  <p class="hint">初回の成功した取得では、既存の未読を記録するだけで一斉通知しません。</p>
                </div>
                <span class="pill muted">記録のみ</span>
              </div>
              <div class="setting-row">
                <div>
                  <label class="row-title" for="first-run-test">初回起動時にテスト通知を出す</label>
                  <p class="hint">初回起動の確認用です。未読の一斉通知とは別です。</p>
                </div>
                <label class="toggle">
                  <input id="first-run-test" name="firstRunTest" type="checkbox" />
                  <span>初回起動時にテスト通知を出す</span>
                </label>
              </div>
            </div>

            <div class="row">
              <button type="submit" id="save-settings">設定を保存</button>
            </div>
            <p id="form-error" role="alert"></p>
            <p id="connection-result" class="feedback"></p>
          </form>
        </section>
      </div>
    </div>
  `;
}

function setTab(tab: TabId): void {
  const inbox = tab === "inbox";
  el("tab-inbox").setAttribute("aria-current", inbox ? "page" : "false");
  el("tab-settings").setAttribute("aria-current", inbox ? "false" : "page");
  el("tab-inbox").classList.toggle("active", inbox);
  el("tab-settings").classList.toggle("active", !inbox);
  el("panel-inbox").hidden = !inbox;
  el("panel-settings").hidden = inbox;
  el("crumb").textContent = inbox ? "Backlog / お知らせ" : "Backlog / 設定";
  el("page-title").textContent = inbox ? "お知らせ" : "設定";
  el("main").scrollTop = 0;
}

function monitorLabel(status: AppStatus): string {
  if (status.paused) {
    return "一時停止中";
  }
  if (status.kind === "ok" || status.kind === "idle" || status.kind === "polling") {
    return status.kind === "polling" ? "確認中" : "稼働中";
  }
  return "エラー";
}

function setFormError(message: string): void {
  el("form-error").textContent = message;
}

function applyStatus(status: AppStatus): void {
  el("status-message").textContent = status.message;
  const checked = status.lastCheckedAt ? `最終確認: ${status.lastCheckedAt}` : "最終確認: まだありません";
  el("status-meta").textContent = `${checked} / 未読 ${status.unreadCount} 件`;
  el("unread-count").textContent = String(status.unreadCount);
  const badge = el("status-badge");
  badge.textContent = monitorLabel(status);
  badge.className = `monitor-label ${status.kind}`;
  el("monitor-dot").className = `monitor-dot ${status.paused ? "paused" : status.kind}`;
  const pauseLabel = status.paused ? "再開" : "一時停止";
  el<HTMLButtonElement>("toggle-pause").textContent = pauseLabel;
  const settingsPause = el<HTMLInputElement>("settings-pause");
  settingsPause.checked = status.paused;
  settingsPause.setAttribute("aria-label", status.paused ? "監視を再開" : "監視を一時停止");
  el("settings-pause-label").textContent = status.paused ? "監視を再開" : "監視を一時停止";
}

function applySettings(settings: PublicSettings): void {
  el<HTMLInputElement>("host").value = settings.host;
  el<HTMLInputElement>("interval").value = String(settings.pollIntervalSecs);
  el<HTMLInputElement>("interval").min = String(settings.minPollIntervalSecs);
  el("interval-hint").textContent =
    `最小 ${settings.minPollIntervalSecs} 秒。デフォルトは 60 秒です。`;
  el<HTMLInputElement>("first-run-test").checked = settings.firstRunTestNotification;
  const keyInput = el<HTMLInputElement>("api-key");
  keyInput.value = "";
  keyInput.placeholder = settings.apiKeySet ? "保存済み（変更する場合のみ入力）" : "未設定";
}

function formatLocalTime(value: string | null): string {
  if (!value) {
    return "日時不明";
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return "日時不明";
  }
  return new Intl.DateTimeFormat("ja-JP", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

function bodySummary(item: NotificationItem): string | null {
  if (item.body && item.body.trim()) {
    return item.body.trim();
  }
  if (item.senderName) {
    return `${item.senderName} からのお知らせ`;
  }
  return null;
}

function renderNotifications(items: NotificationItem[]): void {
  const list = el<HTMLUListElement>("notifications-list");
  const empty = el("notifications-empty");
  list.innerHTML = "";
  if (items.length === 0) {
    empty.hidden = false;
    return;
  }
  empty.hidden = true;
  for (const item of items) {
    const li = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "item";
    button.setAttribute("data-notification-id", String(item.id));
    const key = item.issueKey ?? "SPACE";
    button.title = "ブラウザで開く";
    button.innerHTML = `
      <span class="pill"></span>
      <div class="item-copy">
        <div class="item-title"></div>
        <div class="item-body"></div>
        <time class="item-time"></time>
      </div>
      <span class="open-icon" aria-hidden="true">
        <svg viewBox="0 0 20 20" width="16" height="16" focusable="false">
          <path d="M11 3h6v6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
          <path d="M17 3 9 11" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
          <path d="M15 11.5V16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h4.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>
        </svg>
      </span>
    `;
    const pill = button.querySelector(".pill");
    const titleEl = button.querySelector(".item-title");
    const bodyEl = button.querySelector(".item-body");
    const timeEl = button.querySelector(".item-time");
    if (pill) pill.textContent = key;
    if (titleEl) titleEl.textContent = item.summary;
    const summary = bodySummary(item);
    if (bodyEl) {
      bodyEl.textContent = summary ?? "";
      (bodyEl as HTMLElement).hidden = !summary;
    }
    if (timeEl) {
      timeEl.textContent = formatLocalTime(item.created);
      timeEl.setAttribute("datetime", item.created ?? "");
    }
    button.addEventListener("click", () => {
      void invoke("open_notification", { id: item.id }).catch((err: unknown) => {
        setFormError(String(err));
      });
    });
    li.appendChild(button);
    list.appendChild(li);
  }
}

async function refresh(): Promise<void> {
  const [status, settings, notifications] = await Promise.all([
    invoke<AppStatus>("get_status"),
    invoke<PublicSettings>("get_settings"),
    invoke<NotificationItem[]>("get_recent_notifications"),
  ]);
  applyStatus(status);
  applySettings(settings);
  renderNotifications(notifications);
}

async function saveSettings(event: Event): Promise<void> {
  event.preventDefault();
  setFormError("");
  const host = el<HTMLInputElement>("host").value.trim();
  const apiKey = el<HTMLInputElement>("api-key").value;
  const pollIntervalSecs = Number(el<HTMLInputElement>("interval").value);
  const firstRunTestNotification = el<HTMLInputElement>("first-run-test").checked;
  try {
    const saved = await invoke<PublicSettings>("save_settings", {
      host,
      apiKey,
      pollIntervalSecs,
      firstRunTestNotification,
    });
    applySettings(saved);
    await refresh();
    el("main").scrollTop = 0;
  } catch (err) {
    setFormError(String(err));
  }
}

async function testConnection(): Promise<void> {
  setFormError("");
  const resultEl = el("connection-result");
  resultEl.textContent = "接続テスト中…";
  resultEl.className = "feedback";
  const host = el<HTMLInputElement>("host").value.trim();
  const apiKey = el<HTMLInputElement>("api-key").value;
  try {
    const result = await invoke<ConnectionTestResult>("test_connection", { host, apiKey });
    if (result.ok) {
      resultEl.className = "feedback ok-text";
      resultEl.textContent = `接続できました: ${result.userName ?? ""} (${result.userId ?? ""})`;
    } else {
      resultEl.className = "feedback error-text";
      resultEl.textContent = result.error ?? "接続に失敗しました";
    }
  } catch (err) {
    resultEl.className = "feedback error-text";
    resultEl.textContent = String(err);
  }
}

async function checkNow(): Promise<void> {
  setFormError("");
  try {
    await invoke("check_now");
    await refresh();
  } catch (err) {
    setFormError(String(err));
  }
}

async function togglePause(): Promise<void> {
  setFormError("");
  try {
    await invoke("toggle_pause");
    await refresh();
  } catch (err) {
    setFormError(String(err));
  }
}

async function main(): Promise<void> {
  renderShell();
  setTab("inbox");
  el("tab-inbox").addEventListener("click", () => setTab("inbox"));
  el("tab-settings").addEventListener("click", () => setTab("settings"));
  el("settings-form").addEventListener("submit", (event) => {
    void saveSettings(event);
  });
  el("test-connection").addEventListener("click", () => {
    void testConnection();
  });
  el("check-now").addEventListener("click", () => {
    void checkNow();
  });
  el("toggle-pause").addEventListener("click", () => {
    void togglePause();
  });
  el("settings-pause").addEventListener("change", () => {
    void togglePause();
  });
  document.addEventListener("contextmenu", (event) => {
    const target = event.target;
    if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) {
      return;
    }
    event.preventDefault();
  });

  await listen("status-changed", () => {
    void refresh();
  });
  await listen("notifications-updated", () => {
    void refresh();
  });
  await listen<string>("show-tab", (event) => {
    if (event.payload === "settings" || event.payload === "inbox") {
      setTab(event.payload);
    }
  });

  try {
    await refresh();
  } catch (err) {
    setFormError(`初期化に失敗しました: ${String(err)}`);
  }
}

void main();
