import { getVersion } from "@tauri-apps/api/app";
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

const UPDATE_CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;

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
          <h1>Backbell</h1>
          <p>Backlog 非公式</p>
        </div>
        <nav class="nav" aria-label="表示切替">
          <button type="button" class="nav-item active" id="tab-inbox" aria-current="page">
            <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><path d="M5 8a5 5 0 0 1 10 0c0 4 2 5.5 2 5.5H3S5 12 5 8Z" fill="none" stroke="currentColor" stroke-width="1.875" stroke-linejoin="round"/><path d="M8.3 16.8a2 2 0 0 0 3.4 0" fill="none" stroke="currentColor" stroke-width="1.875" stroke-linecap="round"/></svg>
            お知らせ
          </button>
          <button type="button" class="nav-item" id="tab-settings">
            <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><path d="M3 6h6M13 6h4M3 14h2M9 14h8" fill="none" stroke="currentColor" stroke-width="1.875" stroke-linecap="round"/><circle cx="11" cy="6" r="2" fill="none" stroke="currentColor" stroke-width="1.875"/><circle cx="7" cy="14" r="2" fill="none" stroke="currentColor" stroke-width="1.875"/></svg>
            設定
          </button>
        </nav>
        <div class="monitor">
          <span class="monitor-dot" id="monitor-dot"></span>
          <div>
            <p class="monitor-label" id="status-badge" role="status">待機中</p>
            <small id="status-meta"></small>
          </div>
        </div>
      </aside>

      <div class="main" id="main">
        <header class="topbar" data-tauri-drag-region>
          <h2 id="page-title">お知らせ</h2>
          <div class="quick-actions" id="quick-actions">
            <button type="button" id="check-now">今すぐ確認</button>
            <button type="button" class="secondary" id="toggle-pause">一時停止</button>
          </div>
        </header>

        <div class="update-banner" id="update-banner" hidden>
          <p id="update-message" role="status"></p>
          <button type="button" class="secondary" id="install-update">更新して再起動</button>
        </div>

        <p class="status-line" id="status-message">読み込み中…</p>
        <p class="error-text" id="error-message" role="alert"></p>

        <section class="panel" id="panel-inbox" aria-labelledby="page-title">
          <p class="empty" id="notifications-empty" hidden>未読お知らせはありません。</p>
          <div class="connect-prompt" id="connect-prompt" hidden>
            <p>接続すると、自分宛ての未読お知らせがここに並びます。</p>
            <button type="button" id="open-settings">接続を設定</button>
          </div>
          <ul class="notifications" id="notifications-list" aria-label="未読お知らせ"></ul>
        </section>

        <section class="panel" id="panel-settings" aria-labelledby="page-title" hidden>
          <form id="settings-form">
            <h3>接続</h3>
            <div class="group-card">
              <div class="setting-row">
                <label for="host">Backlog スペースホスト</label>
                <input id="host" name="host" type="text" autocomplete="off" placeholder="example.backlog.jp" required />
              </div>
              <div class="setting-row">
                <label for="api-key">Backlog API キー</label>
                <input id="api-key" name="apiKey" type="password" autocomplete="off" placeholder="未設定" />
              </div>
              <div class="setting-row">
                <p class="result" id="connection-result" role="status"></p>
                <button type="button" class="secondary" id="test-connection">接続テスト</button>
              </div>
            </div>

            <h3>自動確認</h3>
            <div class="group-card">
              <div class="setting-row">
                <label for="interval">確認間隔（秒）</label>
                <input id="interval" name="interval" type="number" min="15" step="1" value="60" />
              </div>
            </div>

            <button type="submit" id="save-settings">設定を保存</button>
          </form>

          <h3>通知</h3>
          <div class="group-card">
            <div class="setting-row">
              <div>
                <p>OS 通知のテスト</p>
                <p class="result" id="test-notification-result" role="status"></p>
              </div>
              <button type="button" class="secondary" id="send-test-notification">テスト通知を送る</button>
            </div>
          </div>

          <h3>更新</h3>
          <div class="group-card">
            <div class="setting-row">
              <div>
                <p id="current-version"></p>
                <p class="result" id="update-result" role="status"></p>
              </div>
              <button type="button" class="secondary" id="check-update">更新を確認</button>
            </div>
          </div>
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
  el("quick-actions").hidden = !inbox;
  el("panel-inbox").hidden = !inbox;
  el("panel-settings").hidden = inbox;
  el("page-title").textContent = inbox ? "お知らせ" : "設定";
  el("main").scrollTop = 0;
}

function monitorLabel(status: AppStatus): string {
  if (status.paused) {
    return "一時停止中";
  }
  switch (status.kind) {
    case "ok":
      return "稼働中";
    case "polling":
      return "確認中";
    case "idle":
      return "待機中";
    default:
      return "エラー";
  }
}

function setError(message: string): void {
  el("error-message").textContent = message;
  if (message) {
    el("main").scrollTop = 0;
  }
}

function applyStatus(status: AppStatus): void {
  el("status-message").textContent = status.message;
  el("status-meta").textContent = status.lastCheckedAt ? `最終確認: ${status.lastCheckedAt}` : "";
  const badge = el("status-badge");
  badge.textContent = monitorLabel(status);
  badge.className = `monitor-label ${status.kind}`;
  el("monitor-dot").className = `monitor-dot ${status.paused ? "paused" : status.kind}`;
  el("toggle-pause").textContent = status.paused ? "再開" : "一時停止";
}

function applySettings(settings: PublicSettings): void {
  el<HTMLInputElement>("host").value = settings.host;
  el<HTMLInputElement>("interval").value = String(settings.pollIntervalSecs);
  el<HTMLInputElement>("interval").min = String(settings.minPollIntervalSecs);
  const keyInput = el<HTMLInputElement>("api-key");
  keyInput.value = "";
  keyInput.placeholder = settings.apiKeySet ? "保存済み（変更する場合のみ入力）" : "未設定";
}

function formatLocalTime(value: string | null): string | null {
  if (!value) {
    return null;
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return null;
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

function applyEmptyState(items: NotificationItem[], settings: PublicSettings, status: AppStatus): void {
  const empty = items.length === 0;
  const checked = status.lastCheckedAt !== null && monitorLabel(status) !== "エラー";
  el("check-now").classList.toggle("secondary", !settings.apiKeySet);
  el("connect-prompt").hidden = !empty || settings.apiKeySet;
  el("notifications-empty").hidden = !empty || !settings.apiKeySet || !checked;
}

function renderNotifications(items: NotificationItem[]): void {
  const list = el<HTMLUListElement>("notifications-list");
  list.innerHTML = "";
  for (const item of items) {
    const li = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "item";
    button.setAttribute("data-notification-id", String(item.id));
    button.title = "ブラウザで開く";
    button.innerHTML = `
      <div class="item-copy">
        <div class="item-title"></div>
        <div class="item-body"></div>
        <div class="item-meta">
          <span class="item-key"></span>
          <time class="item-time"></time>
        </div>
      </div>
      <span class="open-icon" aria-hidden="true">
        <svg viewBox="0 0 20 20" width="16" height="16" focusable="false">
          <path d="M11 3h6v6" fill="none" stroke="currentColor" stroke-width="1.875" stroke-linecap="round"/>
          <path d="M17 3 9 11" fill="none" stroke="currentColor" stroke-width="1.875" stroke-linecap="round"/>
          <path d="M15 11.5V16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h4.5" fill="none" stroke="currentColor" stroke-width="1.875" stroke-linecap="round"/>
        </svg>
      </span>
    `;
    const keyEl = button.querySelector(".item-key");
    const titleEl = button.querySelector(".item-title");
    const bodyEl = button.querySelector(".item-body");
    const timeEl = button.querySelector(".item-time");
    if (keyEl) keyEl.textContent = item.issueKey;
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
        setError(String(err));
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
  applyEmptyState(notifications, settings, status);
}

async function saveSettings(event: Event): Promise<void> {
  event.preventDefault();
  setError("");
  const host = el<HTMLInputElement>("host").value.trim();
  const apiKey = el<HTMLInputElement>("api-key").value;
  const pollIntervalSecs = Number(el<HTMLInputElement>("interval").value);
  try {
    const saved = await invoke<PublicSettings>("save_settings", {
      host,
      apiKey,
      pollIntervalSecs,
    });
    applySettings(saved);
    await refresh();
    el("main").scrollTop = 0;
  } catch (err) {
    setError(String(err));
  }
}

async function testConnection(): Promise<void> {
  setError("");
  const resultEl = el("connection-result");
  resultEl.textContent = "接続テスト中…";
  resultEl.className = "result";
  const host = el<HTMLInputElement>("host").value.trim();
  const apiKey = el<HTMLInputElement>("api-key").value;
  try {
    const result = await invoke<ConnectionTestResult>("test_connection", { host, apiKey });
    if (result.ok) {
      resultEl.className = "result ok-text";
      resultEl.textContent = `接続できました: ${result.userName ?? ""} (${result.userId ?? ""})`;
    } else {
      resultEl.className = "result error-text";
      resultEl.textContent = result.error ?? "接続に失敗しました";
    }
  } catch (err) {
    resultEl.className = "result error-text";
    resultEl.textContent = String(err);
  }
}

async function sendTestNotification(): Promise<void> {
  const button = el<HTMLButtonElement>("send-test-notification");
  const result = el("test-notification-result");
  button.disabled = true;
  result.className = "result";
  result.textContent = "送信中…";
  try {
    await invoke("send_test_notification");
    result.className = "result ok-text";
    result.textContent = "テスト通知を送りました（届かない場合は OS の通知設定を確認してください）";
  } catch (err) {
    result.className = "result error-text";
    result.textContent = String(err);
  } finally {
    button.disabled = false;
  }
}

async function checkNow(): Promise<void> {
  setError("");
  try {
    await invoke("check_now");
    await refresh();
  } catch (err) {
    setError(String(err));
  }
}

async function togglePause(): Promise<void> {
  setError("");
  try {
    await invoke("toggle_pause");
    await refresh();
  } catch (err) {
    setError(String(err));
  }
}

async function checkUpdate(): Promise<string | null> {
  const version = await invoke<string | null>("check_update");
  el("update-banner").hidden = version === null;
  if (version !== null) {
    el("update-message").textContent = `Backbell v${version} が利用できます`;
  }
  return version;
}

async function checkUpdateManually(): Promise<void> {
  const button = el<HTMLButtonElement>("check-update");
  const result = el("update-result");
  button.disabled = true;
  result.textContent = "確認中…";
  try {
    const version = await checkUpdate();
    result.textContent = version === null ? "最新版です" : "";
    if (version !== null) {
      el("main").scrollTop = 0;
    }
  } catch (err) {
    result.textContent = String(err);
  } finally {
    button.disabled = false;
  }
}

async function checkUpdateInBackground(): Promise<void> {
  try {
    await checkUpdate();
  } catch (err) {
    console.warn(err);
  }
}

async function installUpdate(): Promise<void> {
  const button = el<HTMLButtonElement>("install-update");
  button.disabled = true;
  button.textContent = "更新中…";
  try {
    await invoke("install_update");
  } catch (err) {
    el("update-message").textContent = String(err);
    button.disabled = false;
    button.textContent = "更新して再起動";
  }
}

async function main(): Promise<void> {
  renderShell();
  setTab("inbox");
  el("tab-inbox").addEventListener("click", () => setTab("inbox"));
  el("tab-settings").addEventListener("click", () => setTab("settings"));
  el("open-settings").addEventListener("click", () => setTab("settings"));
  el("settings-form").addEventListener("submit", (event) => {
    void saveSettings(event);
  });
  el("test-connection").addEventListener("click", () => {
    void testConnection();
  });
  el("send-test-notification").addEventListener("click", () => {
    void sendTestNotification();
  });
  el("check-now").addEventListener("click", () => {
    void checkNow();
  });
  el("toggle-pause").addEventListener("click", () => {
    void togglePause();
  });
  el("check-update").addEventListener("click", () => {
    void checkUpdateManually();
  });
  el("install-update").addEventListener("click", () => {
    void installUpdate();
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
    setError(`初期化に失敗しました: ${String(err)}`);
  }

  el("current-version").textContent = `バージョン ${await getVersion()}`;
  void checkUpdateInBackground();
  setInterval(() => void checkUpdateInBackground(), UPDATE_CHECK_INTERVAL_MS);
}

void main();
